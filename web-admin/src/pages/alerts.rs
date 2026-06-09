use yew::prelude::*;
use crate::services::api::{get_mock_alerts, AlertLevel};
use chrono::Local;

#[function_component(Alerts)]
pub fn alerts() -> Html {
    let alerts = get_mock_alerts();
    let critical_count = alerts.iter().filter(|a| matches!(a.level, AlertLevel::Critical)).count();
    let error_count = alerts.iter().filter(|a| matches!(a.level, AlertLevel::Error)).count();
    let warning_count = alerts.iter().filter(|a| matches!(a.level, AlertLevel::Warning)).count();
    let info_count = alerts.iter().filter(|a| matches!(a.level, AlertLevel::Info)).count();

    html! {
        <div class="alerts-page">
            <div class="page-header">
                <h1>{"告警中心"}</h1>
                <div class="page-subtitle">{"查看和管理系统告警信息"}</div>
            </div>

            <div class="alert-stats">
                <div class="alert-stat alert-stat-critical">
                    <div class="alert-stat-value">{critical_count}</div>
                    <div class="alert-stat-label">{"严重"}</div>
                </div>
                <div class="alert-stat alert-stat-error">
                    <div class="alert-stat-value">{error_count}</div>
                    <div class="alert-stat-label">{"错误"}</div>
                </div>
                <div class="alert-stat alert-stat-warning">
                    <div class="alert-stat-value">{warning_count}</div>
                    <div class="alert-stat-label">{"警告"}</div>
                </div>
                <div class="alert-stat alert-stat-info">
                    <div class="alert-stat-value">{info_count}</div>
                    <div class="alert-stat-label">{"信息"}</div>
                </div>
            </div>

            <div class="panel">
                <div class="panel-header">
                    <h3>{"告警列表"}</h3>
                    <div class="filter-tabs">
                        <button class="filter-tab active">{"全部"}</button>
                        <button class="filter-tab">{"未处理"}</button>
                        <button class="filter-tab">{"已处理"}</button>
                    </div>
                </div>
                <div class="alert-list">
                    {alerts.iter().map(|alert| {
                        let level_class = match alert.level {
                            AlertLevel::Info => "alert-row-info",
                            AlertLevel::Warning => "alert-row-warning",
                            AlertLevel::Error => "alert-row-error",
                            AlertLevel::Critical => "alert-row-critical",
                        };
                        let level_text = match alert.level {
                            AlertLevel::Info => "信息",
                            AlertLevel::Warning => "警告",
                            AlertLevel::Error => "错误",
                            AlertLevel::Critical => "严重",
                        };
                        let level_icon = match alert.level {
                            AlertLevel::Info => "ℹ",
                            AlertLevel::Warning => "⚠",
                            AlertLevel::Error => "✕",
                            AlertLevel::Critical => "⚡",
                        };
                        html! {
                            <div class={format!("alert-row {}", level_class)}>
                                <div class="alert-row-indicator"></div>
                                <div class="alert-row-content">
                                    <div class="alert-row-header">
                                        <span class={format!("alert-level-badge alert-level-{}", level_text.to_lowercase())}>
                                            <span class="alert-level-icon">{level_icon}</span>
                                            {level_text}
                                        </span>
                                        <span class="alert-time">
                                            {alert.timestamp.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S").to_string()}
                                        </span>
                                    </div>
                                    <div class="alert-row-body">
                                        <div class="alert-message">{&alert.message}</div>
                                        <div class="alert-meta">
                                            <span class="alert-device">
                                                <span class="meta-icon">{"📡"}</span>
                                                {&alert.device}
                                            </span>
                                            <span class="alert-tag">
                                                <span class="meta-icon">{"🏷"}</span>
                                                {&alert.tag}
                                            </span>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        }
                    }).collect::<Html>()}
                </div>
            </div>

            <style>
                {r#"
                .alerts-page {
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

                .alert-stats {
                    display: grid;
                    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
                    gap: 12px;
                    margin-bottom: 24px;
                }

                .alert-stat {
                    background: linear-gradient(135deg, #161b22 0%, #0d1117 100%);
                    border: 1px solid #30363d;
                    border-radius: 10px;
                    padding: 16px;
                    text-align: center;
                    position: relative;
                    overflow: hidden;
                }

                .alert-stat::before {
                    content: '';
                    position: absolute;
                    top: 0;
                    left: 0;
                    right: 0;
                    height: 3px;
                }

                .alert-stat-critical::before { background: #da3633; }
                .alert-stat-error::before { background: #f85149; }
                .alert-stat-warning::before { background: #d29922; }
                .alert-stat-info::before { background: #58a6ff; }

                .alert-stat-value {
                    font-size: 28px;
                    font-weight: 700;
                    margin-bottom: 4px;
                }

                .alert-stat-label {
                    font-size: 13px;
                    color: #8b949e;
                }

                .alert-stat-critical .alert-stat-value { color: #da3633; }
                .alert-stat-error .alert-stat-value { color: #f85149; }
                .alert-stat-warning .alert-stat-value { color: #d29922; }
                .alert-stat-info .alert-stat-value { color: #58a6ff; }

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

                .filter-tabs {
                    display: flex;
                    gap: 4px;
                    background: #0d1117;
                    padding: 4px;
                    border-radius: 8px;
                    border: 1px solid #30363d;
                }

                .filter-tab {
                    padding: 6px 16px;
                    border: none;
                    background: transparent;
                    color: #8b949e;
                    font-size: 13px;
                    cursor: pointer;
                    border-radius: 6px;
                    transition: all 0.2s ease;
                }

                .filter-tab:hover {
                    color: #c9d1d9;
                }

                .filter-tab.active {
                    background: #1f6feb;
                    color: white;
                }

                .alert-list {
                    display: flex;
                    flex-direction: column;
                }

                .alert-row {
                    display: flex;
                    border-bottom: 1px solid #21262d;
                    transition: background 0.2s ease;
                }

                .alert-row:last-child {
                    border-bottom: none;
                }

                .alert-row:hover {
                    background: rgba(255, 255, 255, 0.02);
                }

                .alert-row-indicator {
                    width: 4px;
                    flex-shrink: 0;
                }

                .alert-row-info .alert-row-indicator { background: #58a6ff; }
                .alert-row-warning .alert-row-indicator { background: #d29922; }
                .alert-row-error .alert-row-indicator { background: #f85149; }
                .alert-row-critical .alert-row-indicator { background: #da3633; }

                .alert-row-content {
                    flex: 1;
                    padding: 16px 20px;
                }

                .alert-row-header {
                    display: flex;
                    align-items: center;
                    justify-content: space-between;
                    margin-bottom: 8px;
                    flex-wrap: wrap;
                    gap: 8px;
                }

                .alert-level-badge {
                    display: inline-flex;
                    align-items: center;
                    gap: 6px;
                    padding: 4px 12px;
                    border-radius: 4px;
                    font-size: 12px;
                    font-weight: 600;
                    text-transform: uppercase;
                }

                .alert-level-icon {
                    font-size: 12px;
                }

                .alert-level-信息 {
                    background: rgba(88, 166, 255, 0.15);
                    color: #58a6ff;
                }

                .alert-level-警告 {
                    background: rgba(210, 153, 34, 0.15);
                    color: #d29922;
                }

                .alert-level-错误 {
                    background: rgba(248, 81, 73, 0.15);
                    color: #f85149;
                }

                .alert-level-严重 {
                    background: rgba(218, 54, 51, 0.15);
                    color: #da3633;
                }

                .alert-time {
                    font-size: 12px;
                    color: #6e7681;
                }

                .alert-row-body {
                }

                .alert-message {
                    font-size: 14px;
                    color: #c9d1d9;
                    margin-bottom: 8px;
                    line-height: 1.5;
                }

                .alert-meta {
                    display: flex;
                    gap: 20px;
                    flex-wrap: wrap;
                }

                .alert-device, .alert-tag {
                    display: inline-flex;
                    align-items: center;
                    gap: 6px;
                    font-size: 13px;
                    color: #8b949e;
                }

                .meta-icon {
                    font-size: 12px;
                }

                @media (max-width: 768px) {
                    .alerts-page {
                        padding: 16px;
                    }
                    .alert-stats {
                        grid-template-columns: repeat(2, 1fr);
                    }
                    .alert-row-content {
                        padding: 12px 16px;
                    }
                }
                "#}
            </style>
        </div>
    }
}
