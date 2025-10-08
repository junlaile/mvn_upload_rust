# Maven仓库上传工具 (Rust版)

高性能的Rust工具，用于将本地Maven仓库中的构件批量上传到Nexus3仓库。

## 🚀 功能特性

- ✅ **智能路径识别** - 支持版本目录、artifact目录、group目录
- ✅ **Maven Classifier支持** - 支持源码包、文档包、平台特定JAR等
- ✅ **多文件上传** - 自动上传POM、JAR、WAR、EAR等所有相关文件
- ✅ **智能跳过已存在组件** - 自动检测避免重复上传
- ✅ **可靠的重试机制** - 可配置的重试次数和间隔
- ✅ **灵活的配置管理** - 支持TOML配置文件和环境变量
- ✅ **实时进度跟踪** - 美观的进度条和详细的上传报告
- ✅ **结构化日志** - 可配置的日志级别和详细的错误信息

## 📦 安装

### 从源码构建

```bash
# 克隆项目
git clone <repository-url>
cd mvn_upload_rust

# 构建项目
cargo build --release

# 生成的可执行文件位于 target/release/mvn_upload_rust.exe (Windows) 或 target/release/mvn_upload_rust (Linux/macOS)
```

## ⚙️ 配置

### 方式一：TOML配置文件（推荐）

创建配置文件 `~/.mvn_upload/config.toml`：

```bash
# 自动创建示例配置文件
mvn_upload_rust --create-config
```

配置文件格式：

```toml
[nexus]
url = "http://127.0.0.1:58081/nexus"
username = "admin"
password = "your_password"

[upload]
max_retries = 3        # 最大重试次数
retry_delay = 3        # 重试间隔（秒）
timeout = 30           # 请求超时时间（秒）
chunk_size = 8192      # 上传块大小

[logging]
level = "INFO"         # 日志级别：DEBUG, INFO, WARN, ERROR
# file_path = "upload.log"  # 可选：日志文件路径
```

### 方式二：环境变量

```bash
# Nexus3连接配置
export NEXUS_URL="http://127.0.0.1:58081/nexus"
export NEXUS_USERNAME="admin"
export NEXUS_PASSWORD="your_password"

# 上传配置（可选）
export UPLOAD_MAX_RETRIES="3"
export UPLOAD_RETRY_DELAY="3"
export UPLOAD_TIMEOUT="30"
export UPLOAD_CHUNK_SIZE="8192"

# 日志配置（可选）
export LOG_LEVEL="INFO"
export LOG_FILE_PATH="upload.log"
```

## 🎯 使用方法

### 基本使用

```bash
# 上传指定目录
mvn_upload_rust "D:\apache\maven\repository\io\netty"

# 预览模式（只扫描不上传）
mvn_upload_rust "D:\apache\maven\repository\io\netty" --dry-run

# 指定仓库类型
mvn_upload_rust "D:\apache\maven\repository\io\netty" --repository-type releases
```

### 高级用法

```bash
# 使用命令行参数覆盖配置
mvn_upload_rust "D:\apache\maven\repository\io\netty" \
  --nexus-url "http://your-nexus:8081/nexus" \
  --username "admin" \
  --password "your-password" \
  --repository-type auto
```

## 📋 命令选项

| 选项 | 描述 | 默认值 |
|------|------|--------|
| `<repository_path>` | Maven仓库路径 | 必需 |
| `--nexus-url` | Nexus3服务器URL | 配置文件中的值 |
| `--username` | Nexus3用户名 | 配置文件中的值 |
| `--password` | Nexus3密码 | 配置文件中的值 |
| `--repository-type` | 目标仓库类型 | `auto` |
| `--dry-run` | 预览模式 | - |
| `--create-config` | 创建配置文件 | - |

### 仓库类型说明

- `auto` - 自动检测（SNAPSHOT版本→snapshots仓库，其他→releases仓库）
- `releases` - 强制上传到releases仓库
- `snapshots` - 强制上传到snapshots仓库

## 📁 支持的路径格式

1. **版本目录**：`D:\repo\io\netty\netty-all\4.1.117.Final`
2. **Artifact目录**：`D:\repo\io\netty\netty-transport`
3. **Group目录**：`D:\repo\io\netty`
4. **仓库根目录**：`D:\repo`

## 📄 支持的文件类型

- **POM文件** (`.pom`) - Maven项目对象模型
- **JAR文件** (`.jar`) - Java归档文件
- **源码包** (`-sources.jar`) - 源代码归档
- **文档包** (`-javadoc.jar`) - API文档
- **WAR文件** (`.war`) - Web应用归档
- **EAR文件** (`.ear`) - 企业应用归档
- **Classifier文件** - 如 `-linux-x86_64.jar` 等平台特定文件

## 🏗️ 项目结构

```
mvn_upload_rust/
├── src/
│   ├── main.rs          # 主入口和CLI解析
│   ├── config.rs        # 配置管理模块
│   ├── scanner.rs       # Maven仓库扫描器
│   ├── uploader.rs      # Nexus3上传器
│   └── progress.rs      # 进度跟踪器
├── Cargo.toml           # 项目配置和依赖
├── CLAUDE.md            # Claude Code开发指南
└── README.md            # 项目文档
```

## 🔧 故障排除

### 常见问题

#### 1. 组件发现数量为0

**症状**：扫描结果显示"Components found: 0"

**解决方案**：
- 检查路径是否正确且存在
- 确保目录包含`.pom`或`.jar`文件
- 验证目录结构符合Maven标准

```bash
# 使用--dry-run检查扫描结果
mvn_upload_rust "your/path" --dry-run
```

#### 2. 上传失败 - 认证错误

**症状**：`401 Unauthorized` 错误

**解决方案**：
- 检查Nexus3服务器是否运行
- 验证用户名和密码是否正确
- 确认用户有相应仓库的上传权限

#### 3. 上传失败 - 连接超时

**症状**：连接超时错误

**解决方案**：
- 检查网络连接
- 调整`UPLOAD_TIMEOUT`配置
- 验证Nexus3服务状态

#### 4. 调试问题

**启用详细日志**：

```bash
# 设置日志级别为DEBUG
export LOG_LEVEL="DEBUG"

# 或在配置文件中设置
[logging]
level = "DEBUG"
```

### 日志分析

```bash
# 常见日志信息
INFO  Successfully connected to Nexus3 server          # 连接成功
WARN  Upload attempt 1 failed                           # 重试中
INFO  Component already exists, skipping               # 跳过已存在
ERROR All upload attempts failed                       # 上传失败
```

## 🚀 快速开始

### 1. 配置连接

```bash
# 创建配置文件
mvn_upload_rust --create-config

# 编辑配置文件
~/.mvn_upload/config.toml
```

### 2. 预览上传

```bash
# 预览模式，不上传文件
mvn_upload_rust "D:\apache\maven\repository\io\netty" --dry-run
```

### 3. 执行上传

```bash
# 实际上传
mvn_upload_rust "D:\apache\maven\repository\io\netty"
```

## 📊 性能优势

相比Python版本：

- **更快的执行速度** - Rust的零成本抽象和高效内存管理
- **更低的内存占用** - 无需Python运行时环境
- **单一可执行文件** - 无需管理依赖和虚拟环境
- **更好的错误处理** - 编译时类型检查和运行时错误恢复
- **并发安全** - 内置的线程安全保证

## 🤝 贡献

欢迎提交Issue和Pull Request来改进这个项目。

### 开发环境设置

```bash
# 克隆项目
git clone <repository-url>
cd mvn_upload_rust

# 安装Rust工具链
rustup update stable

# 运行测试
cargo test

# 代码格式化
cargo fmt

# 代码检查
cargo clippy
```

## 📄 许可证

MIT License - 详见 [LICENSE](LICENSE) 文件

## 🔗 相关链接

- [Nexus3官方文档](https://help.sonatype.com/repomanager3)
- [Maven仓库布局规范](https://maven.apache.org/repository/layout.html)
- [Rust官方文档](https://doc.rust-lang.org/)

---

**注意**：本工具仅用于合法的Maven仓库管理用途。请确保您有权限上传相关构件到目标Nexus3仓库。