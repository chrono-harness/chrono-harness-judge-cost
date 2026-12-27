# chrono-harness-judge-cost

[English](README.md) · [安装与验证](.chrono-harness/USAGE.zh-CN.md) · [中文规范](spec/catalog.zh-CN.json)

比较变更前后的声明成本。

## 查询一次操作的实测窗口

按[安装步骤](.chrono-harness/USAGE.zh-CN.md)准备后，维护者判断继续取证还有多少时间时，运行 `chrono-judge-cost window-v1`。标准输入是一份 JSON，最多 64 MiB。对同一操作从第一次开始到最后一次完成只提供一份窗口和一份原始预算。

```json
{
  "workload": "read@revision-1",
  "start_ms": 100,
  "end_ms": 180,
  "budget_ms": 100,
  "samples": [
    {"workload":"read@revision-1","source":"receipt/1","start_ms":110,"end_ms":130,"error":"timeout","cpu_ms":5},
    {"workload":"read@revision-1","source":"receipt/2","start_ms":150,"end_ms":170,"error":null,"cpu_ms":2}
  ]
}
```

生产方按固定输入、工具、平台和操作标识工作量，按同一时钟的毫秒时间先后列出所有实际尝试，用唯一原件定位符标识来源。未执行的沿用作业不计入尝试。成功用 `error: null`，失败填写稳定的错误类别。调用方负责原件认证、范围和时间精度，命令只比较提交的观察值。

示例得到 `status=comparable`、`attempts=2`、`errors={"timeout":1}`、`elapsed_ms=80`、`remaining_ms=20` 和 `cpu_ms=7`。墙钟包括等待。每次重试共享原预算，用尽时剩余为零。CPU 毫秒和 IO 字节分别累加，峰值驻留内存字节取最大值。任一尝试未测的坐标返回 null，预算未知时剩余额度也为 null。错误次数只表示本窗口的观测，是否持续和是否继续由使用方决定。

### 排查未知结果

没有样本、来源重复、工作量不同、时间倒置或越界、并行重叠、算术溢出时返回 `status=unknown`、原因和可用的样本位置，不返回局部合计。上述两类报告均输出到 stdout 并退出 0。格式和读写错误退出 2，诊断发往 stderr。Verus 覆盖入口选择、区间关系和剩余预算，原生测试覆盖样本解码和汇总。

### 判断剩余额度

决策端可在每条尝试上注明非空的 `fact`，省略时以 `workload` 为键。报告中 `evidence[键].sources` 按顺序列出所有原件，`cost_ms` 取该事实首次尝试开始至末次尝试结束的墙钟跨度。末次失败或跨度为零时成本未知。示例中 `read@revision-1` 的实测取证耗时是 60 毫秒，剩余 20 毫秒不足以再做一次同等耗时的操作。不同事实的跨度可能包含彼此的等待，不可相加。共享额度只按整个窗口扣减一次。

窗口以 `start_ms` 和原预算固定截止时间。截止前已启动的尝试即使超时也保留，`overrun_ms` 是整窗超过额度的毫秒数，预算未知时为 null。到期或到期后开始新尝试返回 `unknown` 与对应来源。只有同一工作量、可比且剩余额度为正、足够覆盖已测成本时，决策端才可考虑取证。时钟、原件身份和调查结束后的拒绝派发由调用方负责。

## 声明成本

从集成工作树运行 `mise exec -- ./check.sh`，按 Git 变更和本仓 FILEMAP 执行检查。成本报告、测试、工具清单与检查登记的变更会选中正式报告用例和产品、独立预期两个 Verus 根。CI 汇总读取该单元当天保留的真实报告。其余没有证明根的程序文件仍保留未知覆盖。

### 清理前保全原件

在任务工作树内运行检查。原始进程输出、汇总、Verus 产物及 Cargo 临时文件随工作树过期，可长期使用的结果应在 24 小时窗口内转存。在主检出运行 `mise exec -- chrono-worktree maintain --host-root . --config .chrono-harness/worktree.json` 可执行一轮工作树维护。独占执行者核对身份、租约与源码保全情况，然后回收符合条件的产物。

长期主检出的原生编译使用专属的 `.chrono-harness/native-check/`。整次标准检查持有工作树租约。同一项维护在取得排他租约后批量回收已登记的临时目录，包括检查中断后遗留的 Cargo 文件。需要跨期使用的报告应在下一次维护前转存。外置 `CARGO_TARGET_DIR` 由调用方维护。迁移前遗留的 `target/check.*` 需先确认所有者和使用情况，再转存或移除。

### 核对报告

遇到 `E_COST_REFERENCE` 时，在两端登记中核对报错的成员和模型，补正缺少的声明后重新生成报告。

运行 `chrono-judge-cost --protocol chrono-judge/v1` 时，程序调用已安装的 `chrono-harness judge-pipeline`。runner 核对封存请求、读取宿主限额、记录日志，并调用 `chrono-judge-filemap cost-inputs-v1` 取得两端的已解释登记、完整变更范围和 Git 观察。FILEMAP 使用已安装的 registration 命令。runner 随后调用同一成本程序的 `report-v1` 生成判定与成本报告。

`report-v1` 直接从 stdin 读取一份由生产者准备的 JSON，包含 `base`、`candidate`、`impact` 和 `binding`。它向 stdout 输出状态、findings 和 `outputs.costs`。

`report-v1` 和 `window-v1` 可使用固定版本的 [chrono-bulk 库](https://github.com/chrono-harness/chrono-harness-runner/tree/6987f8bd72036b7e46fa0acec9380b03c667067d/crates/bulk)。调用方用操作名和原始请求字节创建一次 `Exchange`，通过 `configure` 只给当前子进程设置 `CHRONO_BULK_V1`，将 `input` 写入 stdin。成功后用 `finish` 核验 stdout。失败时保留原错误，释放本次交换，不重放。

请求和响应分别选择通道。正文小于 64 MiB 且未超管道预算时直接收发。否则发送端写入私有文件，管道只传 80 字节回执。协商上限最多为 256 MiB，收件时校验文件身份、长度和摘要。传输无效时退出 2。未协商时 stdin 仍可读取最多 64 MiB。

报告在基线和候选的原登记表中分别查找。文件和测试按名称取首次出现的声明，项目和脚本选取该负责方的全部文件。Verus 验证报告使用每个入选成员的实际路径和原登记索引作为排序键。Rust 标准库按元组顺序排序，首先按 UTF-8 路径，再按原索引排列同名成员。证明根按排好的键顺次使用原索引读取模型，保留第一个失败。原生报告测试核对实际排序、首错，以及两端原登记行和成本模型的 JSON Pointer。成本模型名按 RFC 6901 逐字符编码，Verus 验证任意 Unicode 字符的输出和独立解码结果。Rust 标准库负责字符迭代与字符串拼接，serde_json 负责在原登记表中解析指针。

证明根从同一个成员成本结构读取模型、成员身份和来源。serde_json 按请求的键观察原模型，缺字段和显式 null 均产生缺失坐标。Verus 验证四个坐标的键、顺序，以及用该模型的 `basis` 原值作为 unknown 的原因。unknown 为空时报告返回 `pass` 和零条 finding，有一个或多个条目时返回 `warn` 和一条 `W_COST_UNKNOWN`。runner 使用这些判定字段，mixed 通过前置结果读取 `outputs.costs` 中的两端声明和绑定。

`report-v1` 的根覆盖读取预算、报告判断和退出决策。常规命令的根覆盖分派、子命令参数和委托错误状态。证明根把原登记行的模型键、成员名和两个指针绑定到同一选择，并保留拒绝原因和标识。外部接口使用 Rust 标准库的有序集合迭代、元组排序、按原键查询、无符号索引十进制转换和字符序列拼接。serde_json 负责字段观察与编解码。文件描述符、读写、诊断和进程替换使用标准库及 OS 接口。原生入口和下游检查验收这些边界。FILEMAP 对登记和 impact 的解释以及 runner 的协议处理由各自生产者负责。

主检出的一次完整检查会产生 `.chrono-harness/state/preparation/` 和 `collection/` 中的报告。单独运行本仓单元时，报告写入 `cost/`。三个目录位于同一个 `.chrono-harness/state/` 下，在上方维护轮次中回收。需要跨期使用的原件请在下一批次前转存；持有已登记读者租约时会保全。首次启用前已有的报告，由持有者核对、转存后显式接管。

## 维护规范

在实现 PR 中更新本产品能力的行为、验收条件和前置依赖。可在组织入口运行 `mise exec -- chrono-spec list judge-cost` 浏览本仓条款。[中文规范](spec/catalog.zh-CN.json) · [英文登记源](spec/catalog.json) · [SPEC 协议](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.md)
