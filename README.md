# DriveMemory

**Remember what is on a drive that is no longer connected.**

DriveMemory is a local-first Windows catalog for external drives and media
libraries. It keeps a read-only index of file names, paths, sizes, timestamps,
and volume identity so you can search a disk even after unplugging it.

This is an early `0.1.1` preview. The first milestone provides the Rust core
and CLI; the desktop UI, media previews, local semantic search, and MCP server
are intentionally deferred.

拔掉硬盘，也还能搜到里面有什么。

DriveMemory 是一个本地优先的外置盘与素材目录索引器。第一版提供 Rust 核心库和命令行工具：

- 扫描磁盘或指定文件夹，建立只读索引。
- 记住 Windows 卷 GUID，不依赖容易变化的盘符。
- 源盘断开后仍可搜索文件名和相对路径。
- 重连同一物理卷后，将索引路径映射到当前盘符。
- 重复扫描时增量更新，并清理已经删除的文件。
- 数据只保存在本机 SQLite 数据库中。

## 下载

Windows 用户可以从 [GitHub Releases](https://github.com/WODE25500/drivememory/releases)
下载 `drivememory.exe`。当前版本尚未进行代码签名，SmartScreen 可能显示提示。

## 当前状态

`0.1.1` 是第一里程碑的补丁版本，只做索引核心和 CLI。桌面 UI、缩略图、媒体时长、本地语义搜索和 MCP 接口尚未实现。

## 运行

需要 Rust 1.89 或更新版本。

```powershell
cargo build --release -p drivememory
```

扫描一个目录：

```powershell
.\target\release\drivememory.exe scan "E:\Media"
```

搜索已经建立的离线索引：

```powershell
.\target\release\drivememory.exe search "蓝色灯光"
```

查看硬盘和索引统计：

```powershell
.\target\release\drivememory.exe volumes
.\target\release\drivememory.exe stats
```

默认数据库位于系统本地数据目录下的 `DriveMemory/catalog.db`。可以用全局参数指定其他位置：

```powershell
.\target\release\drivememory.exe --catalog ".\catalog.db" search "演出"
```

## 结构

```text
crates/
  drivememory-core/   扫描、卷识别、SQLite 索引和搜索
  drivememory-cli/    面向用户的命令行
docs/
  product-spec.md     产品边界、用户和第一版验收标准
```

## 已知限制

- 第一里程碑只索引文件名和目录路径，尚未读取视频、音频或图片内容。
- Windows 使用卷 GUID 识别物理卷；非 Windows 平台目前只提供便携路径标识，尚未完成可与 Windows 对齐的卷识别。
- 权限不足或已经消失的文件会被记录为扫描警告，不会中止整个扫描。
- FTS5 trigram 搜索用于三字符及以上查询；更短的查询会退回到本地 `LIKE` 搜索。

## 数据与隐私

- 当前 CLI 不访问网络、不包含遥测，也不会读取或上传文件内容。
- 索引数据库以明文 SQLite 文件保存在本机，其中包含文件名、相对路径、大小和修改时间。
- 请不要把 `catalog.db` 当作可公开分享的文件；它可能暴露用户的目录结构和文件名。
- 删除索引条目不会删除源文件。目前尚未提供 GUI 清理命令，可以关闭程序后删除数据库重新扫描。
- 项目只申请读取用户主动选择目录的权限，不请求管理员权限。

安全报告方式见 [SECURITY.md](SECURITY.md)。

版本变更记录见 [CHANGELOG.md](CHANGELOG.md)。

