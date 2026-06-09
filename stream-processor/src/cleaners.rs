use async_trait::async_trait;
use gateway_core::{DataPoint, DataValue, Quality, GatewayError};
use crate::pipeline::PipelineStage;
use std::collections::HashMap;
use std::sync::RwLock;

pub struct OutlierFilter {
    thresholds: RwLock<HashMap<String, Threshold>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Threshold {
    pub min: f64,
    pub max: f64,
}

impl OutlierFilter {
    pub fn new() -> Self {
        Self {
            thresholds: RwLock::new(HashMap::new()),
        }
    }

    pub fn set_threshold(&self, tag: impl Into<String>, min: f64, max: f64) {
        self.thresholds.write().unwrap().insert(
            tag.into(),
            Threshold { min, max },
        );
    }

    pub fn remove_threshold(&self, tag: &str) {
        self.thresholds.write().unwrap().remove(tag);
    }
}

impl Default for OutlierFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PipelineStage for OutlierFilter {
    fn name(&self) -> &str {
        "outlier_filter"
    }

    async fn process(&self, input: DataPoint) -> Result<Option<DataPoint>, GatewayError> {
        let value = match input.value.as_f64() {
            Some(v) => v,
            None => return Ok(Some(input)),
        };

        let thresholds = self.thresholds.read().unwrap();
        if let Some(threshold) = thresholds.get(&input.tag) {
            if value < threshold.min || value > threshold.max {
                let mut dp = input;
                dp.quality = Quality::Bad;
                return Ok(Some(dp));
            }
        }

        Ok(Some(input))
    }
}

pub struct QualityFilter {
    drop_bad: bool,
    drop_uncertain: bool,
}

impl QualityFilter {
    pub fn new() -> Self {
        Self {
            drop_bad: true,
            drop_uncertain: false,
        }
    }

    pub fn drop_uncertain(mut self, drop: bool) -> Self {
        self.drop_uncertain = drop;
        self
    }
}

impl Default for QualityFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PipelineStage for QualityFilter {
    fn name(&self) -> &str {
        "quality_filter"
    }

    async fn process(&self, input: DataPoint) -> Result<Option<DataPoint>, GatewayError> {
        match input.quality {
            Quality::Good => Ok(Some(input)),
            Quality::Bad => {
                if self.drop_bad {
                    Ok(None)
                } else {
                    Ok(Some(input))
                }
            }
            Quality::Uncertain => {
                if self.drop_uncertain {
                    Ok(None)
                } else {
                    Ok(Some(input))
                }
            }
        }
    }
}

pub struct UnitConverter {
    conversions: RwLock<HashMap<String, Conversion>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Conversion {
    pub factor: f64,
    pub offset: f64,
    pub target_unit: &'static str,
}

impl UnitConverter {
    pub fn new() -> Self {
        Self {
            conversions: RwLock::new(HashMap::new()),
        }
    }

    pub fn add_conversion(&self, tag: impl Into<String>, factor: f64, offset: f64, target_unit: &'static str) {
        self.conversions.write().unwrap().insert(
            tag.into(),
            Conversion { factor, offset, target_unit },
        );
    }
}

impl Default for UnitConverter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PipelineStage for UnitConverter {
    fn name(&self) -> &str {
        "unit_converter"
    }

    async fn process(&self, mut input: DataPoint) -> Result<Option<DataPoint>, GatewayError> {
        let value = match input.value.as_f64() {
            Some(v) => v,
            None => return Ok(Some(input)),
        };

        let conversions = self.conversions.read().unwrap();
        if let Some(conv) = conversions.get(&input.tag) {
            let converted = value * conv.factor + conv.offset;
            input.value = DataValue::Float(converted);
            input.metadata.insert("unit".to_string(), conv.target_unit.to_string());
        }

        Ok(Some(input))
    }
}

pub struct TagRenamer {
    mappings: RwLock<HashMap<String, String>>,
}

impl TagRenamer {
    pub fn new() -> Self {
        Self {
            mappings: RwLock::new(HashMap::new()),
        }
    }

    pub fn add_mapping(&self, from: impl Into<String>, to: impl Into<String>) {
        self.mappings.write().unwrap().insert(from.into(), to.into());
    }
}

impl Default for TagRenamer {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PipelineStage for TagRenamer {
    fn name(&self) -> &str {
        "tag_renamer"
    }

    async fn process(&self, mut input: DataPoint) -> Result<Option<DataPoint>, GatewayError> {
        let mappings = self.mappings.read().unwrap();
        if let Some(new_name) = mappings.get(&input.tag) {
            input.tag = new_name.clone();
        }
        Ok(Some(input))
    }
}
