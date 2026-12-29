# DriveMemory

[English](README.md) | 简体中文

**拔掉硬盘，也还能搜到里面有什么。**

DriveMemory 是一个本地优先的 Windows 外置盘与素材目录索引器。它保存文件名、路径、大小、时间和卷身份的只读索引，因此拔盘后仍然可以搜索磁盘内容。

当前是 `0.1.2` 预览版。第一里程碑提供 Rust 核心和 CLI；桌面 UI、媒体预览、本地语义搜索和 MCP 接口暂未实现。

## 功能

- 扫描磁盘或指定素材文件夹，建立只读 SQLite 索引。
- 使用 Windows 卷 GUID 识别物理卷，不依赖容易变化的盘符。
- 源盘断开后仍可搜索文件名和相对路径。
- 同一物理卷重连后，将索引路径映射到当前盘符。
- 重复扫描时增量更新，并清理已经删除的文件。
- 所有索引数据只保存在本机。

## 下载

Windows 程序可从 [GitHub Releases](https://github.com/WODE25500/drivememory/releases) 下载。当前二进制尚未进行代码签名，SmartScreen 可能显示提示。

## 构建

需要 Rust 1.89 或更新版本。

```powershell
cargo build --release -p drivememory
```

## 使用

```powershell
.\target\release\drivememory.exe scan "E:\Media"
.\target\release\drivememory.exe search "蓝色灯光"
.\target\release\drivememory.exe volumes
.\target\release\drivememory.exe sources
.\target\release\drivememory.exe stats
```

默认数据库位于系统本地数据目录下的 `DriveMemory/catalog.db`。可以用全局 `--catalog` 参数指定其他位置。

## 已知限制

- 第一里程碑只索引文件名和目录路径，不读取媒体内容或生成缩略图。
- Windows 使用卷 GUID；其他平台目前只提供便携路径标识。
- 权限不足或消失的文件会被记录为扫描警告。
- 三字符以下查询使用本地 `LIKE` 搜索。

## 数据与隐私

- CLI 不访问网络，不包含遥测。
- 索引数据库是明文 SQLite 文件，包含本地路径和文件名，请勿公开分享。
- 删除索引条目不会删除源文件。
- 程序只读取用户选择的目录，不请求管理员权限。

安全策略见 [SECURITY.md](SECURITY.md)，版本记录见 [CHANGELOG.md](CHANGELOG.md)。
