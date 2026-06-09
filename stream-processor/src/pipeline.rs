use async_trait::async_trait;
use gateway_core::{DataPoint, AggregatedData, GatewayError};
use tokio::sync::mpsc;
use tracing::debug;

#[async_trait]
pub trait PipelineStage: Send + Sync {
    fn name(&self) -> &str;
    async fn process(&self, input: DataPoint) -> Result<Option<DataPoint>, GatewayError>;
}

pub struct Pipeline {
    stages: Vec<Box<dyn PipelineStage>>,
    input_tx: mpsc::Sender<DataPoint>,
    output_rx: Option<mpsc::Receiver<DataPoint>>,
    aggregated_rx: Option<mpsc::Receiver<AggregatedData>>,
}

impl Pipeline {
    pub fn new(buffer_size: usize) -> (Self, mpsc::Sender<DataPoint>, mpsc::Receiver<DataPoint>) {
        let (input_tx, input_rx) = mpsc::channel(buffer_size);
        let (output_tx, output_rx) = mpsc::channel(buffer_size);

        let pipeline = Self {
            stages: Vec::new(),
            input_tx: input_tx.clone(),
            output_rx: None,
            aggregated_rx: None,
        };

        tokio::spawn(async move {
            pipeline_runner(input_rx, output_tx, vec![]).await;
        });

        (pipeline, input_tx, output_rx)
    }

    pub fn add_stage(&mut self, stage: Box<dyn PipelineStage>) {
        self.stages.push(stage);
    }

    pub fn input_sender(&self) -> mpsc::Sender<DataPoint> {
        self.input_tx.clone()
    }

    pub fn take_output_receiver(&mut self) -> Option<mpsc::Receiver<DataPoint>> {
        self.output_rx.take()
    }

    pub fn take_aggregated_receiver(&mut self) -> Option<mpsc::Receiver<AggregatedData>> {
        self.aggregated_rx.take()
    }
}

async fn pipeline_runner(
    mut input_rx: mpsc::Receiver<DataPoint>,
    output_tx: mpsc::Sender<DataPoint>,
    stages: Vec<Box<dyn PipelineStage>>,
) {
    while let Some(data_point) = input_rx.recv().await {
        let mut current = Some(data_point);
        let mut should_emit = true;

        for stage in &stages {
            let dp = match current.take() {
                Some(dp) => dp,
                None => break,
            };

            match stage.process(dp).await {
                Ok(Some(dp)) => {
                    current = Some(dp);
                }
                Ok(None) => {
                    should_emit = false;
                    debug!("Data point filtered out by stage: {}", stage.name());
                    break;
                }
                Err(e) => {
                    tracing::warn!("Pipeline stage {} error: {}", stage.name(), e);
                    should_emit = false;
                    break;
                }
            }
        }

        if should_emit {
            if let Some(dp) = current {
                if output_tx.send(dp).await.is_err() {
                    break;
                }
            }
        }
    }
}
