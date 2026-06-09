use gateway_core::{ProtocolPlugin, GatewayError, PLUGIN_CREATE_SYMBOL, PluginCreateFn};
use libloading::{Library, Symbol};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::{info, warn, error};

pub struct PluginManager {
    plugins: HashMap<String, Arc<dyn ProtocolPlugin>>,
    libraries: Vec<Library>,
    plugin_dir: PathBuf,
}

impl PluginManager {
    pub fn new<P: AsRef<Path>>(plugin_dir: P) -> Self {
        Self {
            plugins: HashMap::new(),
            libraries: Vec::new(),
            plugin_dir: plugin_dir.as_ref().to_path_buf(),
        }
    }

    pub fn load_plugins(&mut self) -> Result<(), GatewayError> {
        if !self.plugin_dir.exists() {
            warn!("Plugin directory does not exist: {:?}", self.plugin_dir);
            return Ok(());
        }

        let entries = std::fs::read_dir(&self.plugin_dir)
            .map_err(|e| GatewayError::PluginError(format!("Failed to read plugin dir: {}", e)))?;

        for entry in entries {
            let entry = entry.map_err(|e| GatewayError::PluginError(format!("Dir entry error: {}", e)))?;
            let path = entry.path();

            if self.is_plugin_file(&path) {
                match self.load_plugin(&path) {
                    Ok(plugin) => {
                        let name = plugin.name().to_string();
                        info!("Loaded plugin: {} v{}", name, plugin.version());
                        self.plugins.insert(name, Arc::from(plugin));
                    }
                    Err(e) => {
                        error!("Failed to load plugin {:?}: {}", path, e);
                    }
                }
            }
        }

        Ok(())
    }

    fn is_plugin_file(&self, path: &Path) -> bool {
        if let Some(ext) = path.extension() {
            let ext = ext.to_string_lossy().to_lowercase();
            return ext == "so" || ext == "dll" || ext == "dylib";
        }
        false
    }

    fn load_plugin(&mut self, path: &Path) -> Result<Box<dyn ProtocolPlugin>, GatewayError> {
        let library = unsafe { Library::new(path) }
            .map_err(|e| GatewayError::PluginError(format!("Failed to load library: {}", e)))?;

        let plugin = unsafe {
            let func: Symbol<PluginCreateFn> = library.get(PLUGIN_CREATE_SYMBOL)
                .map_err(|e| GatewayError::PluginError(format!("Missing _plugin_create symbol: {}", e)))?;
            Box::from_raw(func())
        };

        self.libraries.push(library);
        Ok(plugin)
    }

    pub fn get_plugin(&self, name: &str) -> Option<Arc<dyn ProtocolPlugin>> {
        self.plugins.get(name).cloned()
    }

    pub fn list_plugins(&self) -> Vec<PluginInfo> {
        self.plugins.values().map(|p| PluginInfo {
            name: p.name().to_string(),
            version: p.version().to_string(),
            description: p.description().to_string(),
        }).collect()
    }

    pub fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    pub fn reload(&mut self) -> Result<(), GatewayError> {
        self.plugins.clear();
        self.libraries.clear();
        self.load_plugins()
    }
}

unsafe impl Send for PluginManager {}
unsafe impl Sync for PluginManager {}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PluginInfo {
    pub name: String,
    pub version: String,
    pub description: String,
}
