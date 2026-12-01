//! Roadmap contract from the selected Copier release and this host's answers.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// Bind the running host adapter to this existing Verus operation.
pub fn native_compiler_check() -> &'static str {
    include_str!("../../check.sh")
}

pub fn deployed_ci_installer() -> &'static str {
    include_str!("install.sh")
}

pub fn deployed_tool_installer() -> (source: &'static str) {
    include_str!("../install-tools.sh")
}

pub fn installer_digest_matches(digest: &String) -> (accepted: bool)
    ensures accepted == (digest@ == "d935fa15e1040c22cdfd188a7aa1e7e0bb2ed733098b60ffd68c7630768a0788"@),
{
    *digest == "d935fa15e1040c22cdfd188a7aa1e7e0bb2ed733098b60ffd68c7630768a0788".to_string()
}

/// Both deployed files are inputs to this proof compilation and its native test.
pub fn deployed_roadmap() -> (&'static str, &'static str) {
    (include_str!("../../.github/roadmap.cjs"), include_str!("../../.github/workflows/issue-roadmap.yml"))
}

pub fn deployed_roadmap_lock() -> &'static str {
    include_str!("../../.github/workflows/actions.lock")
}

pub fn roadmap_repository(checkout: bool, owner_id: u64, repo_id: u64) -> (accepted: bool)
    ensures accepted == (owner_id == 44036562 && ((checkout && repo_id == 197814629)
        || (!checkout && repo_id == 205262760))),
{
    owner_id == 44036562 && repo_id == (if checkout { 197814629 } else { 205262760 })
}
/// The native caller hashes the actual UTF-8 bytes embedded above.
pub fn roadmap_matches(script: &String, workflow: &String) -> (accepted: bool)
    ensures accepted == (script@ == "86e97ab0ed63be36d37d32e7d164da4e226c6f616685ad4ce1dd75f814095f8a"@ && workflow@ == "73b62b752e59fe9f0be43afe22d07c11b9c8b95382f3067053c5188ac06d93e0"@),
{
    *script == "86e97ab0ed63be36d37d32e7d164da4e226c6f616685ad4ce1dd75f814095f8a".to_string() && *workflow == "73b62b752e59fe9f0be43afe22d07c11b9c8b95382f3067053c5188ac06d93e0".to_string()
}
}

#[cfg(not(verus_keep_ghost))]
mod native {
    use super::*;
    use serde_yaml::Value;

    fn roadmap_digest(source: &str) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(source.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn hosted_installer_consumes_the_fixed_component_executables() {
        let source = deployed_ci_installer();
        assert!(source.contains(r#"chrono-ci) executable=${CHRONO_CI_EXECUTABLE:?"#));
        assert!(source.contains(
            r#"chrono-host-bootstrap) executable=${CHRONO_CI_HOST_BOOTSTRAP_EXECUTABLE:?"#
        ));
        assert!(
            source.contains(r#""$RUNNER_TEMP"/chrono-component.*/"$tool") test -x "$executable""#)
        );
        assert!(source.contains(r#"ln -sfn "$executable" ".chrono-harness/bin/$tool""#));
    }

    #[test]
    fn native_compiler_check_uses_the_installed_selector_before_source_verification() {
        let script = native_compiler_check();
        let selector = r#"chrono-host-bootstrap select-native-cargo-library "$(pwd -P)/$product" "$scratch/build.jsonl""#;
        let source_check = r#"chrono-host-bootstrap check-compiler-sources native "$stem""#;
        let selection = script.find(selector).expect("registered Cargo selector");
        let verification = script.find(source_check).expect("registered source check");
        assert!(selection < verification);
    }

    #[test]
    fn deployed_tool_installer_matches_the_selected_template() {
        let digest = roadmap_digest(deployed_tool_installer());
        assert!(
            installer_digest_matches(&digest),
            "install-tools.sh differs from the selected template"
        );
    }

    fn pinned_release_verifier(workflow: &str) -> Option<String> {
        let prefix = "        uses: chrono-harness/chrono-harness-host-release@";
        let mut used = None;
        let mut projected = String::with_capacity(workflow.len());
        for line in workflow.split_inclusive('\n') {
            let Some(reference) = line.strip_prefix(prefix) else {
                projected.push_str(line);
                continue;
            };
            let sha = reference.strip_suffix('\n')?;
            if sha.len() != 40
                || !sha
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                || sha.bytes().all(|b| b == b'0')
                || used.is_some_and(|other| other != sha)
            {
                return None;
            }
            used = Some(sha);
            projected.push_str(prefix);
            projected.push_str("PINNED\n");
        }
        used.map(|_| projected)
    }

    #[test]
    fn release_verifier_requires_one_pinned_revision() {
        let (_, workflow) = deployed_roadmap();
        let prefix = "        uses: chrono-harness/chrono-harness-host-release@";
        let original = workflow
            .lines()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap();
        let alternative = if original.starts_with('a') {
            "b".repeat(40)
        } else {
            "a".repeat(40)
        };
        let all = workflow.replace(original, &alternative);
        assert_eq!(
            pinned_release_verifier(workflow),
            pinned_release_verifier(&all)
        );
        let one = workflow.replacen(original, &alternative, 1);
        assert!(pinned_release_verifier(&one).is_none());
        assert!(pinned_release_verifier(&workflow.replace(original, "stable")).is_none());
    }

    fn locked_roadmap_reference<'a>(
        lock: &Value,
        workflow: &'a [Value],
        repo: &str,
        checkout: bool,
    ) -> Option<&'a str> {
        let mut matched = None;
        for item in workflow {
            let name = item.as_str()?;
            let (source, reference) = name.split_once('@')?;
            if !source.eq_ignore_ascii_case(repo) {
                continue;
            }
            if source != repo || matched.is_some() {
                return None;
            }
            let entry = lock["dependencies"].get(name)?;
            let sha = entry["commit"].as_str()?.strip_prefix("sha1-")?;
            if reference.is_empty()
                || !reference
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
                || entry["ref"].as_str() != Some(reference)
                || entry
                    .get("hostname")
                    .is_some_and(|v| v.as_str() != Some("github.com"))
                || sha.len() != 40
                || !sha
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                || sha.bytes().all(|b| b == b'0')
                || !roadmap_repository(
                    checkout,
                    entry["owner_id"].as_u64()?,
                    entry["repo_id"].as_u64()?,
                )
            {
                return None;
            }
            matched = Some(name);
        }
        matched
    }

    fn roadmap_structure(workflow: &str, lock: &str) -> Option<String> {
        let lock: Value = serde_yaml::from_str(lock).ok()?;
        if lock["version"].as_str()? != "v0.0.3" {
            return None;
        }
        let mapping = lock["workflows"][".github/workflows/issue-roadmap.yml"].as_sequence()?;
        let checkout = locked_roadmap_reference(&lock, mapping, "actions/checkout", true)?;
        let script = locked_roadmap_reference(&lock, mapping, "actions/github-script", false)?;
        let mut projected = String::with_capacity(workflow.len());
        for line in workflow.split_inclusive('\n') {
            if let Some(value) = line.strip_prefix("      - uses: ") {
                let repository = match value.strip_suffix('\n')? {
                    v if v == checkout => "actions/checkout",
                    v if v == script => "actions/github-script",
                    _ => return None,
                };
                projected.push_str("      - uses: ");
                projected.push_str(repository);
                projected.push_str("@LOCKED\n");
            } else {
                projected.push_str(line);
            }
        }
        Some(projected)
    }

    #[test]
    fn locked_roadmap_rejects_changes_to_its_deployment_contract() {
        let (script, workflow) = deployed_roadmap();
        let lock = deployed_roadmap_lock();
        let script_hash = roadmap_digest(script);
        let accepted = |candidate: &str, lock: &str| {
            pinned_release_verifier(candidate)
                .and_then(|pinned| roadmap_structure(&pinned, lock))
                .is_some_and(|structure| roadmap_matches(&script_hash, &roadmap_digest(&structure)))
        };
        for (expected, changed) in [
            ("actions/checkout@", "other/checkout@"),
            ("contents: read", "contents: write"),
            ("    steps:\n", "    steps:\n      - run: echo extra\n"),
            (".releaseIssue(", ".different("),
        ] {
            let edit = workflow.replacen(expected, changed, 1);
            assert_ne!(edit, workflow);
            assert!(!accepted(&edit, lock));
        }
        for expected in [
            ".github/workflows/issue-roadmap.yml",
            "197814629",
            "205262760",
        ] {
            let edit = lock.replace(expected, "absent");
            assert_ne!(edit, lock);
            assert!(!accepted(workflow, &edit));
        }
        assert!(!accepted(workflow, ""));
    }

    #[test]
    fn deployed_roadmap_matches_the_selected_template() {
        let (script, workflow) = deployed_roadmap();
        let script_hash = roadmap_digest(script);
        let pinned = pinned_release_verifier(workflow)
            .expect("expected one fixed chrono-host-release revision throughout the roadmap");
        let structure = roadmap_structure(&pinned, deployed_roadmap_lock())
            .expect("the roadmap action references must belong to their GitHub workflow lock");
        let workflow_hash = roadmap_digest(&structure);
        assert!(
            roadmap_matches(&script_hash, &workflow_hash),
            "roadmap.cjs or issue-roadmap.yml differs from the selected template"
        );
        assert!(!roadmap_matches(&workflow_hash, &workflow_hash));
        assert!(!roadmap_matches(&script_hash, &script_hash));
    }
}
