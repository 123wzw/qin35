mod components;
mod pages;
mod services;

use yew::prelude::*;
use yew_router::prelude::*;
use components::navbar::Navbar;
use pages::dashboard::Dashboard;
use pages::devices::Devices;
use pages::alerts::Alerts;
use pages::topology::Topology;

#[derive(Clone, Routable, PartialEq)]
pub enum Route {
    #[at("/")]
    Dashboard,
    #[at("/devices")]
    Devices,
    #[at("/alerts")]
    Alerts,
    #[at("/topology")]
    Topology,
    #[not_found]
    #[at("/404")]
    NotFound,
}

fn switch(routes: Route) -> Html {
    match routes {
        Route::Dashboard => html! { <Dashboard /> },
        Route::Devices => html! { <Devices /> },
        Route::Alerts => html! { <Alerts /> },
        Route::Topology => html! { <Topology /> },
        Route::NotFound => html! {
            <div class="not-found">
                <h1>{"404"}</h1>
                <p>{"页面未找到"}</p>
            </div>
        },
    }
}

#[function_component(App)]
pub fn app() -> Html {
    html! {
        <BrowserRouter>
            <div class="app-layout">
                <Navbar />
                <main class="main-content">
                    <Switch<Route> render={switch} />
                </main>
                <style>
                    {r#"
                    .app-layout {
                        display: flex;
                        min-height: 100vh;
                    }

                    .main-content {
                        flex: 1;
                        margin-left: 240px;
                        min-height: 100vh;
                        background-color: #0d1117;
                    }

                    .not-found {
                        display: flex;
                        flex-direction: column;
                        align-items: center;
                        justify-content: center;
                        min-height: 60vh;
                        color: #8b949e;
                    }

                    .not-found h1 {
                        font-size: 72px;
                        color: #58a6ff;
                        margin-bottom: 16px;
                    }

                    .not-found p {
                        font-size: 18px;
                    }

                    @media (max-width: 768px) {
                        .main-content {
                            margin-left: 64px;
                        }
                    }
                    "#}
                </style>
            </div>
        </BrowserRouter>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}
