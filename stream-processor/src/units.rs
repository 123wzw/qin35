use std::collections::HashMap;

pub struct UnitConverterRegistry {
    conversions: HashMap<String, fn(f64) -> f64>,
}

impl UnitConverterRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            conversions: HashMap::new(),
        };
        registry.register_defaults();
        registry
    }

    fn register_defaults(&mut self) {
        self.conversions.insert("c_to_f".to_string(), celsius_to_fahrenheit);
        self.conversions.insert("f_to_c".to_string(), fahrenheit_to_celsius);
        self.conversions.insert("kph_to_mph".to_string(), kph_to_mph);
        self.conversions.insert("mph_to_kph".to_string(), mph_to_kph);
        self.conversions.insert("bar_to_psi".to_string(), bar_to_psi);
        self.conversions.insert("psi_to_bar".to_string(), psi_to_bar);
        self.conversions.insert("kw_to_hp".to_string(), kw_to_hp);
        self.conversions.insert("hp_to_kw".to_string(), hp_to_kw);
    }

    pub fn convert(&self, name: &str, value: f64) -> Option<f64> {
        self.conversions.get(name).map(|f| f(value))
    }

    pub fn register(&mut self, name: String, func: fn(f64) -> f64) {
        self.conversions.insert(name, func);
    }

    pub fn available_conversions(&self) -> Vec<String> {
        self.conversions.keys().cloned().collect()
    }
}

impl Default for UnitConverterRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn celsius_to_fahrenheit(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

pub fn fahrenheit_to_celsius(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0
}

pub fn kph_to_mph(kph: f64) -> f64 {
    kph * 0.621371
}

pub fn mph_to_kph(mph: f64) -> f64 {
    mph / 0.621371
}

pub fn bar_to_psi(bar: f64) -> f64 {
    bar * 14.5038
}

pub fn psi_to_bar(psi: f64) -> f64 {
    psi / 14.5038
}

pub fn kw_to_hp(kw: f64) -> f64 {
    kw * 1.34102
}

pub fn hp_to_kw(hp: f64) -> f64 {
    hp / 1.34102
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_celsius_fahrenheit() {
        assert!((celsius_to_fahrenheit(0.0) - 32.0).abs() < 0.001);
        assert!((celsius_to_fahrenheit(100.0) - 212.0).abs() < 0.001);
        assert!((fahrenheit_to_celsius(32.0) - 0.0).abs() < 0.001);
        assert!((fahrenheit_to_celsius(212.0) - 100.0).abs() < 0.001);
    }

    #[test]
    fn test_registry() {
        let registry = UnitConverterRegistry::new();
        let result = registry.convert("c_to_f", 0.0).unwrap();
        assert!((result - 32.0).abs() < 0.001);
    }
}
