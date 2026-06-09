use yew::prelude::*;
use yew_router::prelude::*;
use crate::Route;

#[function_component(Navbar)]
pub fn navbar() -> Html {
    html! {
        <nav class="sidebar">
            <div class="sidebar-header">
                <div class="logo">
                    <span class="logo-icon">{"⚙"}</span>
                    <span class="logo-text">{"工业网关"}</span>
                </div>
            </div>
            <ul class="nav-list">
                <li class="nav-item">
                    <Link<Route> to={Route::Dashboard} classes="nav-link">
                        <span class="nav-icon">{"📊"}</span>
                        <span>{"仪表板"}</span>
                    </Link<Route>>
                </li>
                <li class="nav-item">
                    <Link<Route> to={Route::Devices} classes="nav-link">
                        <span class="nav-icon">{"📡"}</span>
                        <span>{"设备管理"}</span>
                    </Link<Route>>
                </li>
                <li class="nav-item">
                    <Link<Route> to={Route::Alerts} classes="nav-link">
                        <span class="nav-icon">{"🔔"}</span>
                        <span>{"告警中心"}</span>
                    </Link<Route>>
                </li>
                <li class="nav-item">
                    <Link<Route> to={Route::Topology} classes="nav-link">
                        <span class="nav-icon">{"🔀"}</span>
                        <span>{"数据拓扑"}</span>
                    </Link<Route>>
                </li>
            </ul>
            <div class="sidebar-footer">
                <div class="user-info">
                    <div class="user-avatar">{"A"}</div>
                    <div class="user-details">
                        <div class="user-name">{"管理员"}</div>
                        <div class="user-role">{"系统管理员"}</div>
                    </div>
                </div>
            </div>
            <style>
                {r#"
                .sidebar {
                    width: 240px;
                    height: 100vh;
                    background: linear-gradient(180deg, #161b22 0%, #0d1117 100%);
                    border-right: 1px solid #30363d;
                    display: flex;
                    flex-direction: column;
                    position: fixed;
                    left: 0;
                    top: 0;
                    z-index: 100;
                }

                .sidebar-header {
                    padding: 20px 16px;
                    border-bottom: 1px solid #30363d;
                }

                .logo {
                    display: flex;
                    align-items: center;
                    gap: 12px;
                }

                .logo-icon {
                    font-size: 28px;
                }

                .logo-text {
                    font-size: 18px;
                    font-weight: 600;
                    color: #58a6ff;
                }

                .nav-list {
                    list-style: none;
                    padding: 16px 8px;
                    flex: 1;
                }

                .nav-item {
                    margin-bottom: 4px;
                }

                .nav-link {
                    display: flex;
                    align-items: center;
                    gap: 12px;
                    padding: 12px 16px;
                    color: #8b949e;
                    text-decoration: none;
                    border-radius: 8px;
                    transition: all 0.2s ease;
                    font-size: 14px;
                }

                .nav-link:hover {
                    background-color: #21262d;
                    color: #c9d1d9;
                }

                .nav-link.active {
                    background-color: #1f6feb;
                    color: #ffffff;
                }

                .nav-icon {
                    font-size: 18px;
                    width: 24px;
                    text-align: center;
                }

                .sidebar-footer {
                    padding: 16px;
                    border-top: 1px solid #30363d;
                }

                .user-info {
                    display: flex;
                    align-items: center;
                    gap: 12px;
                }

                .user-avatar {
                    width: 40px;
                    height: 40px;
                    border-radius: 50%;
                    background: linear-gradient(135deg, #58a6ff, #1f6feb);
                    display: flex;
                    align-items: center;
                    justify-content: center;
                    color: white;
                    font-weight: 600;
                    font-size: 16px;
                }

                .user-details {
                    flex: 1;
                }

                .user-name {
                    font-size: 14px;
                    font-weight: 500;
                    color: #c9d1d9;
                }

                .user-role {
                    font-size: 12px;
                    color: #8b949e;
                }

                @media (max-width: 768px) {
                    .sidebar {
                        width: 64px;
                    }
                    .logo-text, .nav-link span:last-child, .user-details {
                        display: none;
                    }
                    .nav-link {
                        justify-content: center;
                    }
                    .user-info {
                        justify-content: center;
                    }
                }
                "#}
            </style>
        </nav>
    }
}
