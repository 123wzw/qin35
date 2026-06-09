use actix_web::Responder;
use super::common::{AppStateData, json_ok};

pub async fn get_plugins(state: AppStateData) -> impl Responder {
    let plugins = state.plugin_manager.list_plugins();
    json_ok(plugins)
}
