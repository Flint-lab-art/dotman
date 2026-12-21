# dotman

`dotman` 是一个 Rust 命令行工具，用于集中存储、比较、编辑和应用配置文件。

## 安装

从 [GitHub Releases](https://github.com/Flint-lab-art/dotman/releases) 下载对应系统的压缩包并解压，将 `dotman` 放入 `PATH`。

从源码安装需要 Rust 和 Make：

```sh
make install
```

默认安装到 `~/.local/bin/dotman`。可使用 `make install PREFIX=/some/path` 或 `BINDIR=/some/path/bin` 修改安装位置。

使用 `dotman completions zsh` 生成 zsh 补全，或运行 `make completions-zsh` 安装到默认目录 `~/.zfunc`。将以下内容加入 `~/.zshrc`：

```sh
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

重启 zsh 或运行 `exec zsh` 加载补全。可通过 `ZSH_COMPLETION_DIR` 修改 Make 安装目录。

## 快速开始

```sh
dotman init
dotman add ~/.zshrc
dotman list
dotman diff zshrc
dotman edit zshrc
dotman apply zshrc
```

`add` 会将文件或整个目录树复制到 dotman 的托管目录并添加一个 manifest 条目。目录结构会保留，符号链接会被拒绝。默认根据文件名或目录名推导名称；可用 `--name` 指定名称，`--target` 指定应用目标。

## 命令

- `dotman init` 交互式设置数据目录、Git 和可选远程地址、应用前备份，以及默认界面。选择 `cli` 或 `tui` 后，直接运行 `dotman` 会进入所选界面；显式子命令仍直接执行。可用 `--path <目录>` 指定数据目录、`--no-git` 关闭 Git 或 `--git` 在非交互模式启用 Git。非交互初始化默认 CLI。
- `dotman add <路径> [--name <名称>] [--target <路径>]` 添加文件或整个目录。
- `dotman list [--plain]` 列出条目；`--plain` 输出制表符分隔数据。
- `dotman status [--plain]` 查看状态：`source-missing`、`target-missing`、`synced`、`different`。脚本格式中的状态保持英文稳定值。
- `dotman diff <名称>` 显示托管文件和目标文件的差异；目录条目会报告新增和有变化的文件。
- `dotman edit <名称>` 使用 `$VISUAL`、`$EDITOR` 或 `vi` 编辑托管文件。
- `dotman apply <名称>...` 应用一个或多个文件或目录条目；目录采用镜像同步，目标中托管目录已不存在的文件会被删除，已有目标会先备份。`--all` 应用全部条目。批量应用会预览并确认，自动化时传入 `--yes`。
- `dotman remove <名称>` 删除 manifest 条目和托管副本，不修改目标文件。
- `dotman git <Git 参数...>` 在 dotman 数据目录运行 Git。
- `dotman sync` 自动暂存并提交数据目录中的变更（提交说明为 `Update dotfiles`），然后推送当前分支到 `origin`。无变更时只执行推送；需要已初始化 Git、配置 `origin` 且当前不处于 detached HEAD。
- `dotman version` 输出当前版本号（也支持 `--version`）。
- `dotman tui` 打开分栏界面。`A` 打开导入弹窗，`n` 打开新建文件弹窗，`/` 搜索，`f` 筛选，方向键或 `j`/`k` 选择，`gg` 跳到列表首项，`G` 跳到末项，PageUp/PageDown 或 `J`/`K` 滚动详情，`a` 应用，`s` 同步 Git，`e` 编辑，`d` 确认删除，`q` 退出。弹窗中用 Tab 切换字段，Enter 前进或确认导入，Ctrl-Enter 创建，Esc 取消。
- `dotman help [命令]` 显示帮助。
- `dotman completions zsh` 输出 zsh 补全脚本；也支持 `bash` 和 `fish`。

## 语言

帮助、CLI 提示和 TUI 根据系统 locale 显示简体中文或英文。检测顺序为 `LC_ALL`、`LC_MESSAGES`、`LANG`；locale 以 `zh` 开头时使用简体中文，其他情况使用英文。示例：

```sh
LC_ALL=zh_CN.UTF-8 dotman --help
LANG=en_US.UTF-8 dotman --help
```

## 数据和设置

默认数据目录为系统配置目录下的 `dotman/`。`dotman init --path <目录>` 会保存自定义目录选择，后续命令会继续使用该目录。`DOTMAN_HOME` 可覆盖当前进程的数据目录；`DOTMAN_CONFIG_DIR` 可修改位置指针所在配置目录。

`config.toml` 支持：

```toml
backup = true
default_ui = "cli" # 或 "tui"
```

默认启用备份。覆盖已有目标时，旧文件会以唯一名称保存到 `backups/`。关闭后应用不会创建备份。manifest 格式见 [manifest.example.toml](manifest.example.toml)。

init 可以初始化 Git 仓库并设置 `origin`，但不会自动提交或推送。

## 开发

```sh
make dev
make release
make test
make check
make package-dev
make package
make install
make clean
```
