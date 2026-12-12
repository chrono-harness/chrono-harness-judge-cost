//! Validate the version, invalid protocol response and sample report before packaging.
#![allow(unexpected_cfgs)]
use vstd::prelude::*;

verus! {
fn decimal(field:&[u8])->(ok:bool)
    ensures ok == (field.len() > 0 && forall |i:int| 0 <= i < field.len() ==> 48 <= #[trigger] field@[i] <= 57),
{
    if field.is_empty() { return false; }
    let mut i = 0;
    while i < field.len()
        invariant i <= field.len(), forall |j:int| 0 <= j < i ==> 48 <= #[trigger] field@[j] <= 57,
        decreases field.len()-i,
    {
        if field[i] < 48 || field[i] > 57 { return false; }
        i+=1;
    }
    true
}

fn expected(status:&String, first:&String, tree:&String)->(ok:bool)
    ensures ok == (status@ == "warn"@ && first@ == "W_COST_UNKNOWN"@ && tree@ == "tree"@),
{
    *status == "warn".to_string() && *first == "W_COST_UNKNOWN".to_string() && *tree == "tree".to_string()
}

fn rejected(code:i32,diagnostic:bool)->(ok:bool)
    ensures ok == (code == 2 && diagnostic),
{ code == 2 && diagnostic }
}

#[cfg(not(verus_keep_ghost))]
mod native {
    use super::{decimal, expected, rejected};
    use serde_json::{Value, json};
    use std::{
        env, fs,
        io::Write,
        path::{Path, PathBuf},
        process::{Command, Stdio},
    };
    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
    type Run<'a> = dyn FnMut(&mut Command, &[u8]) -> Result<(i32, Vec<u8>, Vec<u8>)> + 'a;
    fn execute(cmd: &mut Command, stdin: &[u8]) -> Result<(i32, Vec<u8>, Vec<u8>)> {
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let write = child.stdin.take().unwrap().write_all(stdin);
        let out = child.wait_with_output()?;
        write?;
        Ok((
            out.status.code().ok_or("child terminated by signal")?,
            out.stdout,
            out.stderr,
        ))
    }

    fn query(run: &mut Run<'_>, cmd: &mut Command, input: Value) -> Result<Vec<u8>> {
        let data = if input.is_null() {
            String::new()
        } else {
            format!("{input}\n")
        };
        let (code, out, err) = run(cmd, data.as_bytes())?;
        std::io::stderr().write_all(&err)?;
        if code != 0 {
            return Err(format!("{cmd:?} exited {code}").into());
        }
        Ok(out)
    }

    fn version(line: &str) -> bool {
        let Some(version) = line.strip_prefix("chrono-judge-cost ") else {
            return false;
        };
        let mut fields = version.split('.');
        (0..3).all(|_| fields.next().is_some_and(|field| decimal(field.as_bytes())))
            && fields.next().is_none()
    }

    fn protocol(code: i32, err: &[u8]) -> bool {
        let mut matched = false;
        for line in String::from_utf8_lossy(err).split('\n') {
            if rejected(code, line.contains("E_PROTOCOL:")) {
                println!("{line}");
                matched = true;
            }
        }
        matched
    }

    fn report(binary: &Path, view: Value, impacts: Value, run: &mut Run<'_>) -> Result<()> {
        let request = json!({"base":view,"candidate":view,"impact":impacts["changed_model"],"binding":{"base":"base","candidate":"candidate","candidate_tree":"tree","registry_digest":"registry","context_digest":"context"}});
        let out = query(run, Command::new(binary).arg("report-v1"), request)?;
        let mut last = false;
        for row in serde_json::Deserializer::from_slice(&out).into_iter::<Value>() {
            let row = row?;
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            last = expected(
                &text(&row["status"]),
                &text(&row["findings"][0]["code"]),
                &text(&row["outputs"]["costs"]["binding"]["candidate_tree"]),
            );
            println!("{last}");
        }
        if !last {
            return Err("unexpected report or binding".into());
        }
        Ok(())
    }

    pub fn build() -> Result<()> {
        let temp = PathBuf::from(env::var("RUNNER_TEMP")?);
        let binary = PathBuf::from(env::var("CARGO_TARGET_DIR")?).join("release/chrono-judge-cost");
        let stdout = query(
            &mut execute,
            Command::new(&binary).arg("--version"),
            Value::Null,
        )?;
        let mut found = false;
        for line in String::from_utf8_lossy(&stdout).split('\n') {
            if version(line) {
                println!("{line}");
                found = true;
            }
        }
        if !found {
            return Err("missing release version".into());
        }
        let (code, out, err) = execute(
            Command::new(&binary).args(["--protocol", "chrono-judge/v1"]),
            b"{}\n",
        )?;
        fs::write(temp.join("cost-error"), &err)?;
        std::io::stdout().write_all(&out)?;
        if !protocol(code, &err) {
            return Err(format!("unexpected protocol response, exit {code}").into());
        }
        let dir = Path::new("crates/judge-cost-tests/tests/fixtures");
        let read = |name: &str| -> Result<Value> {
            Ok(serde_json::from_slice(&fs::read(dir.join(name))?)?)
        };
        report(
            &binary,
            read("filemap-view.json")?,
            read("impact-summaries.json")?,
            &mut execute,
        )?;
        let dist = temp.join("dist");
        fs::create_dir(&dist)?;
        fs::copy(
            binary,
            dist.join(format!("chrono-judge-cost-{}", env::var("PLATFORM")?)),
        )?;
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn version_requires_three_decimal_components() {
            for suffix in ["1.2.3", "000.00.2345", "9.99.1"] {
                assert!(version(&format!("chrono-judge-cost {suffix}")));
            }
            for suffix in [
                "",
                ".2.3",
                "1..3",
                "1.2.",
                "+1.2.3",
                "1.2.3-rc1",
                "1.2.3.4",
                "١.2.3",
                "1.2.3\r",
            ] {
                assert!(!version(&format!("chrono-judge-cost {suffix}")));
            }
            assert!(!version("other 1.2.3"));
        }
        #[test]
        fn protocol_requires_both_exit_and_diagnostic() {
            assert!(protocol(2, b"error E_PROTOCOL: bad input\n"));
            assert!(!protocol(1, b"E_PROTOCOL:"));
            assert!(!protocol(2, b"E_PROTOCOL"));
        }
        #[test]
        fn observe_binding_and_first_diagnostic() -> Result<()> {
            let binary = Path::new("/test/chrono-judge-cost");
            for (op, status, code, tree) in [
                (0, "warn", "W_COST_UNKNOWN", "tree"),
                (1, "ok", "W_COST_UNKNOWN", "tree"),
                (2, "warn", "other", "tree"),
                (3, "warn", "W_COST_UNKNOWN", "other"),
            ] {
                let result = report(
                    binary,
                    json!({"v":1}),
                    json!({"changed_model":2}),
                    &mut |cmd, input| {
                        assert_eq!(cmd.get_program(), binary);
                        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["report-v1"]);
                        let request: Value = serde_json::from_slice(input)?;
                        assert_eq!(request["base"], json!({"v":1}));
                        assert_eq!(request["candidate"], request["base"]);
                        assert_eq!(request["impact"], 2);
                        assert_eq!(
                            request["binding"],
                            json!({"base":"base","candidate":"candidate","candidate_tree":"tree","registry_digest":"registry","context_digest":"context"})
                        );
                        let reply = json!({"status":status,"findings":[{"code":code},{"code":"W_COST_UNKNOWN"}],"outputs":{"costs":{"binding":{"candidate_tree":tree}}}});
                        Ok((0, serde_json::to_vec(&reply)?, vec![]))
                    },
                );
                assert_eq!(result.is_ok(), op == 0);
            }
            Ok(())
        }
    }
}

#[cfg(not(verus_keep_ghost))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !std::env::args().skip(1).eq(["--build"]) {
        return Err("expected --build".into());
    }
    native::build()
}
