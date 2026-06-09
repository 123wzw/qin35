use yew::prelude::*;
use crate::services::api::{get_mock_devices, DeviceStatus};
use chrono::Local;

#[function_component(Devices)]
pub fn devices() -> Html {
    let devices = get_mock_devices();
    let online_count = devices.iter().filter(|d| matches!(d.status, DeviceStatus::Online)).count();
    let offline_count = devices.iter().filter(|d| matches!(d.status, DeviceStatus::Offline)).count();
    let error_count = devices.iter().filter(|d| matches!(d.status, DeviceStatus::Error)).count();

    html! {
        <div class="devices-page">
            <div class="page-header">
                <h1>{"设备管理"}</h1>
                <div class="page-subtitle">{"管理和监控所有已接入的设备"}</div>
            </div>

            <div class="summary-cards">
                <div class="summary-card summary-all">
                    <div class="summary-value">{devices.len()}</div>
                    <div class="summary-label">{"全部设备"}</div>
                </div>
                <div class="summary-card summary-online">
                    <div class="summary-value">{online_count}</div>
                    <div class="summary-label">{"在线"}</div>
                </div>
                <div class="summary-card summary-offline">
                    <div class="summary-value">{offline_count}</div>
                    <div class="summary-label">{"离线"}</div>
                </div>
                <div class="summary-card summary-error">
                    <div class="summary-value">{error_count}</div>
                    <div class="summary-label">{"异常"}</div>
                </div>
            </div>

            <div class="panel">
                <div class="panel-header">
                    <h3>{"设备列表"}</h3>
                    <div class="search-box">
                        <span class="search-icon">{"🔍"}</span>
                        <input type="text" placeholder="搜索设备..." class="search-input" />
                    </div>
                </div>
                <div class="table-container">
                    <table class="data-table">
                        <thead>
                            <tr>
                                <th>{"设备ID"}</th>
                                <th>{"设备名称"}</th>
                                <th>{"通信协议"}</th>
                                <th>{"状态"}</th>
                                <th>{"最后在线时间"}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {devices.iter().map(|device| {
                                let status_class = match device.status {
                                    DeviceStatus::Online => "status-online",
                                    DeviceStatus::Offline => "status-offline",
                                    DeviceStatus::Error => "status-error",
                                };
                                let status_text = match device.status {
                                    DeviceStatus::Online => "在线",
                                    DeviceStatus::Offline => "离线",
                                    DeviceStatus::Error => "错误",
                                };
                                let status_icon = match device.status {
                                    DeviceStatus::Online => "●",
                                    DeviceStatus::Offline => "●",
                                    DeviceStatus::Error => "●",
                                };
                                html! {
                                    <tr class="table-row">
                                        <td class="cell-id">
                                            <code>{&device.id.to_string()[..8]}{"..."}</code>
                                        </td>
                                        <td class="cell-name">
                                            <div class="device-name-cell">
                                                <span class="device-icon">{"📡"}</span>
                                                <span>{&device.name}</span>
                                            </div>
                                        </td>
                                        <td class="cell-protocol">
                                            <span class="protocol-badge">{&device.protocol}</span>
                                        </td>
                                        <td class="cell-status">
                                            <span class={format!("status-pill {}", status_class)}>
                                                <span class="status-dot">{status_icon}</span>
                                                {status_text}
                                            </span>
                                        </td>
                                        <td class="cell-time">
                                            {format_time(&device)}
                                        </td>
                                    </tr>
                                }
                            }).collect::<Html>()}
                        </tbody>
                    </table>
                </div>
            </div>

            <style>
                {r#"
                .devices-page {
                    padding: 24px;
                }

                .page-header {
                    margin-bottom: 24px;
                }

                .page-header h1 {
                    font-size: 24px;
                    font-weight: 600;
                    color: #f0f6fc;
                    margin-bottom: 4px;
                }

                .page-subtitle {
                    color: #8b949e;
                    font-size: 14px;
                }

                .summary-cards {
                    display: grid;
                    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
                    gap: 12px;
                    margin-bottom: 24px;
                }

                .summary-card {
                    background: linear-gradient(135deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 10px;
                    padding: 16px;
                    text-align: center;
                }

                .summary-value {
                    font-size: 28px;
                    font-weight: 700;
                    margin-bottom: 4px;
                }

                .summary-label {
                    font-size: 13px;
                    color: #8b949e;
                }

                .summary-all .summary-value { color: #58a6ff; }
                .summary-online .summary-value { color: #3fb950; }
                .summary-offline .summary-value { color: #6e7681; }
                .summary-error .summary-value { color: #f85149; }

                .panel {
                    background: linear-gradient(180deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 12px;
                    overflow: hidden;
                }

                .panel-header {
                    padding: 16px 20px;
                    border-bottom: 1px solid #30363d;
                    display: flex;
                    align-items: center;
                    justify-content: space-between;
                    flex-wrap: wrap;
                    gap: 12px;
                }

                .panel-header h3 {
                    font-size: 16px;
                    font-weight: 600;
                    color: #f0f6fc;
                }

                .search-box {
                    display: flex;
                    align-items: center;
                    background: #0d1117;
                    border: 1px solid #30363d;
                    border-radius: 8px;
                    padding: 0 12px;
                    gap: 8px;
                }

                .search-icon {
                    font-size: 14px;
                    color: #6e7681;
                }

                .search-input {
                    background: transparent;
                    border: none;
                    color: #c9d1d9;
                    padding: 8px 0;
                    font-size: 14px;
                    outline: none;
                    width: 200px;
                }

                .search-input::placeholder {
                    color: #6e7681;
                }

                .table-container {
                    overflow-x: auto;
                }

                .data-table {
                    width: 100%;
                    border-collapse: collapse;
                }

                .data-table th {
                    background: #0d1117;
                    padding: 14px 20px;
                    text-align: left;
                    font-size: 12px;
                    font-weight: 600;
                    color: #8b949e;
                    text-transform: uppercase;
                    letter-spacing: 0.5px;
                    border-bottom: 1px solid #30363d;
                }

                .data-table td {
                    padding: 14px 20px;
                    font-size: 14px;
                    color: #c9d1d9;
                    border-bottom: 1px solid #21262d;
                }

                .table-row:hover {
                    background: rgba(88, 166, 255, 0.05);
                }

                .table-row:last-child td {
                    border-bottom: none;
                }

                .cell-id code {
                    background: #21262d;
                    padding: 4px 8px;
                    border-radius: 4px;
                    font-size: 12px;
                    color: #8b949e;
                    font-family: 'Courier New', monospace;
                }

                .device-name-cell {
                    display: flex;
                    align-items: center;
                    gap: 10px;
                }

                .device-icon {
                    font-size: 18px;
                }

                .protocol-badge {
                    background: rgba(163, 113, 247, 0.15);
                    color: #a371f7;
                    padding: 4px 10px;
                    border-radius: 4px;
                    font-size: 12px;
                    font-weight: 500;
                }

                .status-pill {
                    display: inline-flex;
                    align-items: center;
                    gap: 6px;
                    padding: 5px 12px;
                    border-radius: 20px;
                    font-size: 12px;
                    font-weight: 500;
                }

                .status-dot {
                    font-size: 8px;
                }

                .status-online {
                    background: rgba(63, 185, 80, 0.15);
                    color: #3fb950;
                }

                .status-offline {
                    background: rgba(110, 118, 129, 0.15);
                    color: #6e7681;
                }

                .status-error {
                    background: rgba(248, 81, 73, 0.15);
                    color: #f85149;
                }

                .cell-time {
                    color: #8b949e;
                    font-size: 13px;
                }

                @media (max-width: 768px) {
                    .devices-page {
                        padding: 16px;
                    }
                    .data-table th, .data-table td {
                        padding: 10px 12px;
                    }
                    .search-input {
                        width: 150px;
                    }
                }
                "#}
            </style>
        </div>
    }
}

fn format_time(device: &crate::services::api::Device) -> String {
    let local_time = device.last_seen.with_timezone(&Local);
    match device.status {
        DeviceStatus::Online => "当前在线".to_string(),
        _ => local_time.format("%Y-%m-%d %H:%M:%S").to_string(),
    }
}
