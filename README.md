# Industrial IoT Edge Gateway

工业物联网边缘网关系统，使用 Rust 开发，高性能、内存安全。

## 功能特性

- **多协议支持**: Modbus TCP、OPC UA、MQTT，可动态加载插件
- **数据采集**: 多种采集周期，按标签独立配置
- **数据清洗**: 异常值过滤、质量过滤、单位转换
- **窗口聚合**: 滑动窗口计算平均值、最大值、最小值
- **时序存储**: 基于 TimescaleDB (PostgreSQL) 的高性能时序存储
- **HTTP API**: Actix-web 实现，支持实时查询和历史数据聚合
- **Web 管理界面**: Yew (WASM) 实现，显示设备状态、数据吞吐量、告警
- **插件架构**: 动态加载 .so/.dll/.dylib 插件，新增协议无需重启

## 系统架构

```
┌─────────────────────────────────────────────────────────────┐
│                      Gateway Core                           │
│  (数据模型 / Schema / 协议 Trait / 指标)                     │
└─────────────┬──────────────────────────┬────────────────────┘
              │                          │
   ┌──────────▼─────────┐     ┌──────────▼──────────┐
   │  Protocol Plugins  │     │  Plugin Loader      │
   │  (Modbus/OPCUA/    │     │  (.so 动态加载)      │
   │   MQTT)            │     │                      │
   └──────────┬─────────┘     └─────────────────────┘
              │
   ┌──────────▼─────────┐
   │  Collector         │
   │  (设备采集调度)     │
   └──────────┬─────────┘
              │
   ┌──────────▼─────────┐
   │  Stream Processor  │
   │  清洗 → 聚合        │
   └──────────┬─────────┘
              │
   ┌──────────▼─────────┐
   │  Storage           │
   │  (TimescaleDB)     │
   └──────────┬─────────┘
              │
   ┌──────────▼─────────┐     ┌─────────────────────┐
   │  API Server        │────▶│  Web Admin (Yew)    │
   │  (Actix-web)       │     │  (WASM 前端)         │
   └────────────────────┘     └─────────────────────┘
```

## 项目结构

```
.
├── gateway-core/         # 核心库：数据模型、协议 Trait、配置
├── plugin-loader/        # 动态插件加载器
├── protocol-modbus/      # Modbus TCP 协议插件
├── protocol-opcua/       # OPC UA 协议插件
├── protocol-mqtt/        # MQTT 协议插件
├── stream-processor/     # 流处理管道：清洗、聚合
├── storage/              # TimescaleDB 存储层
├── api-server/           # Actix-web HTTP API 服务
├── web-admin/            # Yew Web 管理界面 (WASM)
├── gateway/              # 主应用入口
├── config.toml           # 示例配置文件
└── Cargo.toml            # Workspace 配置
```

## 快速开始

### 前置要求

- Rust 1.75+
- PostgreSQL 14+ with TimescaleDB 扩展
- Trunk (用于构建 Web 前端)

### 数据库准备

```sql
CREATE DATABASE iot_gateway;
\c iot_gateway
CREATE EXTENSION IF NOT EXISTS timescaledb;
```

### 构建

```bash
# 构建核心和后端服务
cargo build --release

# 构建协议插件
cargo build -p protocol-modbus --release
cargo build -p protocol-opcua --release
cargo build -p protocol-mqtt --release

# 构建 Web 管理界面
cd web-admin
trunk build --release
```

### 运行

```bash
# 复制插件到 plugins 目录
mkdir -p plugins
cp target/release/libprotocol_modbus.so plugins/
cp target/release/libprotocol_opcua.so plugins/
cp target/release/libprotocol_mqtt.so plugins/

# 启动网关
./target/release/gateway -c config.toml
```

## API 接口

### 设备管理

- `GET /api/devices` - 获取所有设备列表
- `GET /api/devices/{id}` - 获取单个设备详情

### 数据查询

- `GET /api/devices/{id}/realtime` - 获取设备实时数据
- `GET /api/devices/{id}/history?tag=xxx&start=xxx&end=xxx` - 历史数据查询
- `GET /api/devices/{id}/aggregate?tag=xxx&start=xxx&end=xxx&bucket=5m` - 聚合数据查询

### 告警

- `GET /api/alerts` - 获取告警列表

### 指标

- `GET /api/metrics` - 获取网关运行指标

### 插件

- `GET /api/plugins` - 获取已加载插件列表

## 插件开发

创建新的协议插件只需实现 `ProtocolPlugin` 和 `DeviceConnection` 两个 trait：

```rust
use gateway_core::{ProtocolPlugin, DeviceConnection, GatewayError, Device};
use async_trait::async_trait;

pub struct MyProtocolPlugin;

#[async_trait]
impl ProtocolPlugin for MyProtocolPlugin {
    fn name(&self) -> &str { "my-protocol" }
    fn version(&self) -> &str { "0.1.0" }
    fn description(&self) -> &str { "My custom protocol plugin" }

    async fn connect(&self, device: &Device) -> Result<Box<dyn DeviceConnection>, GatewayError> {
        // 实现连接逻辑
        Ok(Box::new(MyConnection))
    }

    fn validate_config(&self, config: &std::collections::HashMap<String, String>) -> Result<(), GatewayError> {
        // 配置验证
        Ok(())
    }
}

#[no_mangle]
pub extern "C" fn _plugin_create() -> *mut dyn ProtocolPlugin {
    let plugin = Box::new(MyProtocolPlugin);
    Box::into_raw(plugin)
}
```

编译为动态库后放入 plugins 目录即可被自动加载。

## 配置说明

### HTTP 服务配置

| 字段 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| bind_address | string | 0.0.0.0 | 监听地址 |
| port | int | 8080 | 监听端口 |

### 数据库配置

| 字段 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| url | string | - | PostgreSQL 连接串 |
| max_connections | int | 10 | 最大连接数 |

### 插件配置

| 字段 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| directory | string | ./plugins | 插件目录 |
| enabled | array | [] | 启用的插件列表 |

### 流处理配置

| 字段 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| window_size_seconds | int | 5 | 窗口大小（秒） |
| window_slide_seconds | int | 5 | 滑动间隔（秒） |

## License

MIT
