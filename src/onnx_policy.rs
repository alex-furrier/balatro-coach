//! Pure-Rust ONNX Runtime policy inference for `balatro-coach-SP320M.onnx`.

use std::path::Path;
use std::sync::OnceLock;

use balatro_coach_obs::tensors::{OnnxObsTensors, TensorData};
use ort::environment::Environment;
use ort::session::{Session, SessionInputValue};
use ort::value::Tensor;

static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

fn shared_ort_env() -> Result<&'static Environment, String> {
    ORT_ENV
        .get_or_init(|| {
            ort::init()
                .build()
                .map_err(|e| format!("failed to initialize ONNX environment: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

pub const N_ACTION_TYPES: usize = 19;
pub const N_SUBSETS: usize = 637;
pub const N_PTR_HEADS: usize = 8;
pub const PTR_WIDTH: usize = 24;
pub const MOVE_WIDTH: usize = 24;
pub const TGT_CONS_SLOTS: usize = 16;
pub const TGT_PACK_SLOTS: usize = 5;
pub const MAX_TGT_STEPS: usize = 3;
pub const TGT_HAND_CLASSES: usize = 33;

pub struct OnnxPolicy {
    session: Session,
}

#[derive(Debug, Clone)]
pub struct PolicyOutputs {
    pub type_logits: Vec<f32>,
    pub play_logits: Vec<f32>,
    pub discard_logits: Vec<f32>,
    pub ptr_logits: Vec<f32>,
    pub move_to_logits: Vec<f32>,
    pub tgt_cons_logits: Vec<f32>,
    pub tgt_pack_logits: Vec<f32>,
    pub value: f32,
}

impl OnnxPolicy {
    /// Load an SP320M ONNX policy model on CPU with deterministic single-threaded execution.
    pub fn load(path: &Path) -> Result<Self, String> {
        let env = shared_ort_env()?;
        let mut builder = Session::builder(env)
            .map_err(|e| format!("failed to create ONNX session builder: {e}"))?
            .with_intra_threads(1)
            .map_err(|e| format!("failed to set intra_threads: {e}"))?
            .with_inter_threads(1)
            .map_err(|e| format!("failed to set inter_threads: {e}"))?;

        let session = builder
            .commit_from_file(path)
            .map_err(|e| format!("failed to load ONNX model '{}': {e}", path.display()))?;

        Ok(Self { session })
    }

    /// Run a single batch-1 forward pass over all 25 obs-v5 inputs and return all 8 heads.
    pub fn infer(&mut self, tensors: &OnnxObsTensors) -> Result<PolicyOutputs, String> {
        let named = tensors.onnx_inputs_batch1();
        let mut inputs: Vec<(String, SessionInputValue<'_>)> = Vec::with_capacity(named.len());

        for (name, tensor) in named {
            let value: SessionInputValue<'_> = match tensor {
                TensorData::F32 { shape, data } => Tensor::from_array((shape, data))
                    .map_err(|e| format!("failed to create f32 input '{name}': {e}"))?
                    .into(),
                TensorData::I64 { shape, data } => Tensor::from_array((shape, data))
                    .map_err(|e| format!("failed to create i64 input '{name}': {e}"))?
                    .into(),
            };
            inputs.push((name.to_string(), value));
        }

        let outputs = self
            .session
            .run(inputs)
            .map_err(|e| format!("ONNX inference failed: {e}"))?;

        let type_logits = extract_f32(&outputs, "type_logits", N_ACTION_TYPES)?;
        let play_logits = extract_f32(&outputs, "play_logits", N_SUBSETS)?;
        let discard_logits = extract_f32(&outputs, "discard_logits", N_SUBSETS)?;
        let ptr_logits = extract_f32(&outputs, "ptr_logits", N_PTR_HEADS * PTR_WIDTH)?;
        let move_to_logits = extract_f32(&outputs, "move_to_logits", MOVE_WIDTH * MOVE_WIDTH)?;
        let tgt_cons_logits = extract_f32(
            &outputs,
            "tgt_cons_logits",
            TGT_CONS_SLOTS * MAX_TGT_STEPS * TGT_HAND_CLASSES,
        )?;
        let tgt_pack_logits = extract_f32(
            &outputs,
            "tgt_pack_logits",
            TGT_PACK_SLOTS * MAX_TGT_STEPS * TGT_HAND_CLASSES,
        )?;
        let value_vec = extract_f32(&outputs, "value", 1)?;

        Ok(PolicyOutputs {
            type_logits,
            play_logits,
            discard_logits,
            ptr_logits,
            move_to_logits,
            tgt_cons_logits,
            tgt_pack_logits,
            value: value_vec[0],
        })
    }
}

fn extract_f32(
    outputs: &ort::session::SessionOutputs<'_>,
    name: &str,
    expected_len: usize,
) -> Result<Vec<f32>, String> {
    let val = outputs
        .get(name)
        .ok_or_else(|| format!("missing ONNX output '{name}'"))?;
    let (_shape, slice) = val
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("failed to extract f32 output '{name}': {e}"))?;
    if slice.len() != expected_len {
        return Err(format!(
            "ONNX output '{name}' length {} != expected {expected_len}",
            slice.len()
        ));
    }
    Ok(slice.to_vec())
}
