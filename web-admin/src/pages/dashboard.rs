use yew::prelude::*;
use crate::services::api::{get_mock_dashboard_stats, get_mock_devices, get_mock_alerts, DeviceStatus, AlertLevel};
use chrono::Local;

#[function_component(Dashboard)]
pub fn dashboard() -> Html {
    let stats = get_mock_dashboard_stats();
    let devices = get_mock_devices();
    let alerts = get_mock_alerts();
    let online_rate = if stats.total_devices > 0 {
        (stats.online_devices as f64 / stats.total_devices as f64) * 100.0
    } else {
        0.0
    };

    html! {
        <div class="dashboard">
            <div class="page-header">
                <h1>{"仪表板"}</h1>
                <div class="page-subtitle">
                    {format!("系统概览 · {}", Local::now().format("%Y年%m月%d日"))}
                </div>
            </div>

            <div class="stats-grid">
                <div class="stat-card stat-card-blue">
                    <div class="stat-icon">{"📡"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{stats.total_devices}</div>
                        <div class="stat-label">{"设备总数"}</div>
                    </div>
                </div>
                <div class="stat-card stat-card-green">
                    <div class="stat-icon">{"✅"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{stats.online_devices}</div>
                        <div class="stat-label">{"在线设备"}</div>
                    </div>
                </div>
                <div class="stat-card stat-card-purple">
                    <div class="stat-icon">{"📊"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{format_number(stats.total_data_points)}</div>
                        <div class="stat-label">{"数据点总数"}</div>
                    </div>
                </div>
                <div class="stat-card stat-card-orange">
                    <div class="stat-icon">{"🔔"}</div>
                    <div class="stat-content">
                        <div class="stat-value">{stats.today_alerts}</div>
                        <div class="stat-label">{"今日告警"}</div>
                    </div>
                </div>
            </div>

            <div class="content-grid">
                <div class="panel">
                    <div class="panel-header">
                        <h3>{"在线率统计"}</h3>
                    </div>
                    <div class="panel-body">
                        <div class="progress-section">
                            <div class="progress-ring">
                                <div class="progress-ring-inner">
                                    <span class="progress-value">{format!("{:.1}%", online_rate)}</span>
                                    <span class="progress-label">{"设备在线率"}</span>
                                </div>
                            </div>
                            <div class="progress-legend">
                                <div class="legend-item">
                                    <span class="legend-dot legend-green"></span>
                                    <span>{"在线"}</span>
                                    <span class="legend-value">{stats.online_devices}</span>
                                </div>
                                <div class="legend-item">
                                    <span class="legend-dot legend-gray"></span>
                                    <span>{"离线"}</span>
                                    <span class="legend-value">{stats.total_devices - stats.online_devices}</span>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="panel">
                    <div class="panel-header">
                        <h3>{"设备状态概览"}</h3>
                    </div>
                    <div class="panel-body">
                        <div class="device-list-mini">
                            {devices.iter().take(5).map(|device| {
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
                                html! {
                                    <div class="device-item-mini">
                                        <div class="device-info">
                                            <div class="device-name">{&device.name}</div>
                                            <div class="device-protocol">{&device.protocol}</div>
                                        </div>
                                        <div class={format!("status-badge {}", status_class)}>
                                            {status_text}
                                        </div>
                                    </div>
                                }
                            }).collect::<Html>()}
                        </div>
                    </div>
                </div>
            </div>

            <div class="panel">
                <div class="panel-header">
                    <h3>{"最近告警"}</h3>
                </div>
                <div class="panel-body">
                    <div class="alert-list-mini">
                        {alerts.iter().take(5).map(|alert| {
                            let level_class = match alert.level {
                                AlertLevel::Info => "alert-info",
                                AlertLevel::Warning => "alert-warning",
                                AlertLevel::Error => "alert-error",
                                AlertLevel::Critical => "alert-critical",
                            };
                            let level_text = match alert.level {
                                AlertLevel::Info => "信息",
                                AlertLevel::Warning => "警告",
                                AlertLevel::Error => "错误",
                                AlertLevel::Critical => "严重",
                            };
                            html! {
                                <div class={format!("alert-item-mini {}", level_class)}>
                                    <div class="alert-level">{level_text}</div>
                                    <div class="alert-device">{&alert.device}</div>
                                    <div class="alert-message">{&alert.message}</div>
                                    <div class="alert-time">
                                        {alert.timestamp.with_timezone(&Local).format("%H:%M:%S").to_string()}
                                    </div>
                                </div>
                            }
                        }).collect::<Html>()}
                    </div>
                </div>
            </div>

            <style>
                {r#"
                .dashboard {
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

                .stats-grid {
                    display: grid;
                    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
                    gap: 16px;
                    margin-bottom: 24px;
                }

                .stat-card {
                    background: linear-gradient(135deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 12px;
                    padding: 20px;
                    display: flex;
                    align-items: center;
                    gap: 16px;
                    transition: transform 0.2s ease, box-shadow 0.2s ease;
                }

                .stat-card:hover {
                    transform: translateY(-2px);
                    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
                }

                .stat-icon {
                    font-size: 32px;
                    width: 56px;
                    height: 56px;
                    display: flex;
                    align-items: center;
                    justify-content: center;
                    border-radius: 12px;
                    background: rgba(255, 255, 255, 0.05);
                }

                .stat-content {
                    flex: 1;
                }

                .stat-value {
                    font-size: 28px;
                    font-weight: 700;
                    color: #f0f6fc;
                    margin-bottom: 4px;
                }

                .stat-label {
                    font-size: 13px;
                    color: #8b949e;
                }

                .stat-card-blue { border-left: 4px solid #58a6ff; }
                .stat-card-green { border-left: 4px solid #3fb950; }
                .stat-card-purple { border-left: 4px solid #a371f7; }
                .stat-card-orange { border-left: 4px solid #f0883e; }

                .content-grid {
                    display: grid;
                    grid-template-columns: repeat(auto-fit, minmax(400px, 1fr));
                    gap: 16px;
                    margin-bottom: 24px;
                }

                .panel {
                    background: linear-gradient(180deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 12px;
                    overflow: hidden;
                }

                .panel-header {
                    padding: 16px 20px;
                    border-bottom: 1px solid #30363d;
                }

                .panel-header h3 {
                    font-size: 16px;
                    font-weight: 600;
                    color: #f0f6fc;
                }

                .panel-body {
                    padding: 20px;
                }

                .progress-section {
                    display: flex;
                    align-items: center;
                    gap: 32px;
                }

                .progress-ring {
                    width: 120px;
                    height: 120px;
                    border-radius: 50%;
                    background: conic-gradient(#3fb950 75%, #30363d 75%);
                    display: flex;
                    align-items: center;
                    justify-content: center;
                    flex-shrink: 0;
                }

                .progress-ring-inner {
                    width: 96px;
                    height: 96px;
                    border-radius: 50%;
                    background: #161b22;
                    display: flex;
                    flex-direction: column;
                    align-items: center;
                    justify-content: center;
                }

                .progress-value {
                    font-size: 24px;
                    font-weight: 700;
                    color: #3fb950;
                }

                .progress-label {
                    font-size: 12px;
                    color: #8b949e;
                }

                .progress-legend {
                    flex: 1;
                }

                .legend-item {
                    display: flex;
                    align-items: center;
                    gap: 8px;
                    padding: 8px 0;
                    color: #c9d1d9;
                    font-size: 14px;
                }

                .legend-dot {
                    width: 10px;
                    height: 10px;
                    border-radius: 50%;
                }

                .legend-green { background-color: #3fb950; }
                .legend-gray { background-color: #6e7681; }

                .legend-value {
                    margin-left: auto;
                    font-weight: 600;
                    color: #f0f6fc;
                }

                .device-list-mini {
                    display: flex;
                    flex-direction: column;
                    gap: 12px;
                }

                .device-item-mini {
                    display: flex;
                    align-items: center;
                    justify-content: space-between;
                    padding: 12px;
                    background: rgba(255, 255, 255, 0.02);
                    border-radius: 8px;
                    border: 1px solid #30363d;
                }

                .device-name {
                    font-size: 14px;
                    font-weight: 500;
                    color: #f0f6fc;
                }

                .device-protocol {
                    font-size: 12px;
                    color: #8b949e;
                }

                .status-badge {
                    padding: 4px 10px;
                    border-radius: 20px;
                    font-size: 12px;
                    font-weight: 500;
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

                .alert-list-mini {
                    display: flex;
                    flex-direction: column;
                    gap: 8px;
                }

                .alert-item-mini {
                    display: grid;
                    grid-template-columns: 80px 120px 1fr 80px;
                    gap: 16px;
                    padding: 12px 16px;
                    background: rgba(255, 255, 255, 0.02);
                    border-radius: 8px;
                    border-left: 3px solid transparent;
                    align-items: center;
                }

                .alert-info { border-left-color: #58a6ff; }
                .alert-warning { border-left-color: #d29922; }
                .alert-error { border-left-color: #f85149; }
                .alert-critical { border-left-color: #da3633; }

                .alert-level {
                    font-size: 12px;
                    font-weight: 600;
                    text-transform: uppercase;
                }

                .alert-info .alert-level { color: #58a6ff; }
                .alert-warning .alert-level { color: #d29922; }
                .alert-error .alert-level { color: #f85149; }
                .alert-critical .alert-level { color: #da3633; }

                .alert-device {
                    font-size: 13px;
                    color: #c9d1d9;
                }

                .alert-message {
                    font-size: 13px;
                    color: #8b949e;
                }

                .alert-time {
                    font-size: 12px;
                    color: #6e7681;
                    text-align: right;
                }

                @media (max-width: 768px) {
                    .dashboard {
                        padding: 16px;
                    }
                    .content-grid {
                        grid-template-columns: 1fr;
                    }
                    .alert-item-mini {
                        grid-template-columns: 1fr;
                        gap: 4px;
                    }
                    .alert-time {
                        text-align: left;
                    }
                }
                "#}
            </style>
        </div>
    }
}

fn format_number(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
