//! VRAM / RAM estimator for llama.cpp model loads.
use crate::gguf::ModelInfo;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MIB: f64 = 1024.0 * 1024.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TensorLite {
    pub n: String,
    pub b: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct WeightBreakdown {
    pub core: u64,
    pub experts: u64,
    pub lookup: u64,
}

pub fn is_lookup_tensor(name: &str) -> bool {
    name.contains("per_layer_token_embd")
        || name.contains("ngram")
        || name.starts_with("token_embd")
        || name.starts_with("tok_embd")
        || name.contains("position_embd")
}

pub fn classify_tensors(tensors: &[TensorLite]) -> WeightBreakdown {
    let mut wb = WeightBreakdown::default();
    for t in tensors {
        if t.n.contains("_exps") {
            wb.experts += t.b;
        } else if is_lookup_tensor(&t.n) {
            wb.lookup += t.b;
        } else {
            wb.core += t.b;
        }
    }
    wb
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSlot {
    /// backend device id, e.g. CUDA0
    pub id: String,
    pub name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemInput {
    pub n_ctx: u64,
    /// None or negative = all layers
    pub n_gpu_layers: Option<i64>,
    pub n_batch: u64,
    pub n_ubatch: u64,
    pub cache_k: String,
    pub cache_v: String,
    pub flash_attn: bool,
    pub no_kv_offload: bool,
    pub n_cpu_moe: u64,
    pub cpu_moe: bool,
    /// (regex, buffer type), e.g. ("blk\\.\\d+\\.ffn_.*_exps", "CPU")
    pub override_tensor: Vec<(String, String)>,
    pub split_mode: String,
    pub tensor_split: Vec<f64>,
    pub main_gpu: usize,
    pub parallel: u64,
    pub swa_full: bool,
    pub devices: Vec<DeviceSlot>,
    pub extra_gpu_bytes: u64,
    pub gpu_overhead_bytes: u64,
    pub margin_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_free_bytes: u64,
    pub compute_coef: f64,
    pub custom_cache_bits: BTreeMap<String, f64>,
    pub mmap: bool,
    #[serde(default)]
    pub strata_gpu: bool,
    #[serde(default)]
    pub strata_arena: bool,
    #[serde(default)]
    pub strata_cache_ram_bytes: u64,
    #[serde(default)]
    pub strata_vram_margin_bytes: Option<u64>,
    #[serde(default)]
    pub strata_chunk: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Usage {
    pub weights: u64,
    pub kv: u64,
    pub compute: u64,
    pub overhead: u64,
    pub extra: u64,
}
impl Usage {
    pub fn total(&self) -> u64 {
        self.weights + self.kv + self.compute + self.overhead + self.extra
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    Good,
    Tight,
    No,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceEstimate {
    pub id: String,
    pub name: String,
    pub usage: Usage,
    pub total: u64,
    pub free: u64,
    pub layers: u64,
    pub fit: Fit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Estimate {
    pub devices: Vec<DeviceEstimate>,
    pub cpu: Usage,
    pub cpu_total: u64,
    pub ram_free: u64,
    pub cpu_fit: Fit,
    pub gpu_layers: u64,
    pub n_layers: u64,
    pub output_on_gpu: bool,
    pub kv_per_token_bytes: f64,
    pub fit: Fit,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub moe_vram_pct: Option<f32>,
    #[serde(default)]
    pub disk_bytes: u64,
    #[serde(default)]
    pub disk_experts: u64,
    #[serde(default)]
    pub disk_lookup: u64,
    #[serde(default)]
    pub vram_core: u64,
    #[serde(default)]
    pub vram_experts: u64,
    #[serde(default)]
    pub ram_experts: u64,
    #[serde(default)]
    pub ram_lookup: u64,
    #[serde(default)]
    pub is_strata: bool,
}

pub fn cache_bits(t: &str, custom: &BTreeMap<String, f64>) -> (f64, bool) {
    let t = t.to_lowercase();
    if let Some(b) = custom.get(&t) {
        return (*b, true);
    }
    let b = match t.as_str() {
        "f32" => 32.0,
        "f16" | "bf16" | "" => 16.0,
        "q8_0" | "q8" => 8.5,
        "q8_1" => 9.0,
        "q5_1" => 6.0,
        "q5_0" => 5.5,
        "q4_1" => 5.0,
        "q4_0" | "iq4_nl" | "q4" | "turbo4" => 4.5,
        "turbo4-3" => 4.0,
        "turbo4-2" => 3.5,
        "turbo3" => 3.25,
        "turbo3-2" => 2.75,
        "q2" | "turbo2" => 2.25,
        _ => {
            // try to infer bits from a digit in the name (e.g. "turbo3", "q3_k")
            let d = t.chars().find(|c| c.is_ascii_digit()).and_then(|c| c.to_digit(10));
            return (d.map(|d| d as f64 + 0.5).unwrap_or(4.5), false);
        }
    };
    (b, true)
}

fn layer_of(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("blk.")?;
    rest.split('.').next()?.parse().ok()
}

fn is_swa_layer(info: &ModelInfo, i: usize) -> bool {
    if info.sliding_window.is_none() {
        return false;
    }
    let p = info.swa_pattern.unwrap_or(match info.arch.as_str() {
        "gemma2" | "gpt-oss" | "gptoss" => 2,
        "gemma3" | "gemma3n" => 6,
        "cohere2" | "llama4" => 4,
        _ => 0,
    });
    if p == 0 {
        return false;
    }
    (i as u64 + 1) % p != 0
}

/// Expand tensors list; if absent synthesize from the info (file-size-only estimate).
fn tensors_or_synth(info: &ModelInfo, tensors: &[TensorLite], file_size: u64) -> Vec<TensorLite> {
    if !tensors.is_empty() {
        return tensors.to_vec();
    }
    let total = if info.tensor_bytes > 0 { info.tensor_bytes } else { file_size };
    let nl = info.n_layers.max(1);
    let embd = (total as f64 * 0.04) as u64;
    let per = (total - embd * 2) / nl;
    let mut v = vec![TensorLite { n: "token_embd.weight".into(), b: embd }, TensorLite { n: "output.weight".into(), b: embd }];
    for i in 0..nl {
        if info.n_expert > 0 {
            v.push(TensorLite { n: format!("blk.{i}.attn.weight"), b: per / 10 });
            v.push(TensorLite { n: format!("blk.{i}.ffn_up_exps.weight"), b: per - per / 10 });
        } else {
            v.push(TensorLite { n: format!("blk.{i}.weight"), b: per });
        }
    }
    v
}

pub fn estimate(info: &ModelInfo, tensors: &[TensorLite], file_size: u64, inp: &MemInput) -> Estimate {
    let mut warnings = vec![];
    let tensors = tensors_or_synth(info, tensors, file_size);
    let nl = info.n_layers as usize;
    let ngl = match inp.n_gpu_layers {
        Some(v) if v >= 0 => (v as usize).min(nl + 1),
        _ => nl + 1,
    };
    let ndev = inp.devices.len();
    let ngl = if ndev == 0 { 0 } else { ngl };
    let n_ctx = if inp.n_ctx == 0 { info.ctx_max.unwrap_or(4096) } else { inp.n_ctx };
    if let Some(m) = info.ctx_max {
        if n_ctx > m {
            warnings.push(format!("Контекст {n_ctx} больше обученного ({m}) — нужен RoPE scaling"));
        }
    }
    let ubatch = inp.n_ubatch.max(1).min(inp.n_batch.max(1));

    // ---- layer → device assignment
    // device index per layer; None = CPU. Offloaded layers are the last `ngl` (output counts as one).
    let first_gpu_layer = (nl + 1).saturating_sub(ngl);
    let mut split: Vec<f64> = if inp.tensor_split.len() == ndev && inp.tensor_split.iter().any(|x| *x > 0.0) {
        inp.tensor_split.clone()
    } else {
        inp.devices.iter().map(|d| d.free_bytes.max(1) as f64).collect()
    };
    if inp.split_mode == "none" && ndev > 0 {
        let mg = inp.main_gpu.min(ndev - 1);
        split = (0..ndev).map(|i| if i == mg { 1.0 } else { 0.0 }).collect();
    }
    let ssum: f64 = split.iter().sum::<f64>().max(1e-9);
    let mut cum = vec![];
    let mut acc = 0.0;
    for s in &split {
        acc += s / ssum;
        cum.push(acc);
    }
    let dev_of_slot = |slot: usize| -> Option<usize> {
        // slot 0..=nl (nl == output)
        if ndev == 0 || slot < first_gpu_layer {
            return None;
        }
        let k = slot - first_gpu_layer;
        let frac = k as f64 / ngl.max(1) as f64;
        Some(cum.iter().position(|c| frac < *c - 1e-12).unwrap_or(ndev - 1))
    };
    let layer_dev: Vec<Option<usize>> = (0..nl).map(dev_of_slot).collect();
    let output_dev = dev_of_slot(nl);

    let ot: Vec<(Regex, String)> = inp
        .override_tensor
        .iter()
        .filter_map(|(r, t)| match Regex::new(r) {
            Ok(re) => Some((re, t.clone())),
            Err(_) => {
                warnings.push(format!("Некорректный regex в -ot: {r}"));
                None
            }
        })
        .collect();

    let mut dev = vec![Usage::default(); ndev];
    let mut layers_on = vec![0u64; ndev];
    let mut cpu = Usage::default();
    for (i, d) in layer_dev.iter().enumerate() {
        if let Some(d) = d {
            layers_on[*d] += 1;
        } else {
            let _ = i;
        }
    }

    for t in &tensors {
        let name = t.n.as_str();
        let mut target: Option<usize> = if let Some(l) = layer_of(name) {
            layer_dev.get(l).copied().flatten()
        } else if name.starts_with("token_embd") || name.starts_with("tok_embd") || name.contains("position_embd") {
            None
        } else if name.starts_with("output") || name.starts_with("lm_head") || name.starts_with("cls") {
            output_dev
        } else {
            output_dev
        };
        if name.contains("_exps") {
            if let Some(l) = layer_of(name) {
                if inp.cpu_moe || (l as u64) < inp.n_cpu_moe {
                    target = None;
                }
            }
        }
        for (re, buft) in &ot {
            if re.is_match(name) {
                let b = buft.to_uppercase();
                target = if b.starts_with("CPU") {
                    None
                } else {
                    inp.devices.iter().position(|d| d.id.eq_ignore_ascii_case(buft)).or(target)
                };
                break;
            }
        }
        match target {
            Some(d) => dev[d].weights += t.b,
            None => cpu.weights += t.b,
        }
    }

    // ---- KV cache
    let (kb, kexact) = cache_bits(&inp.cache_k, &inp.custom_cache_bits);
    let (vb, vexact) = cache_bits(&inp.cache_v, &inp.custom_cache_bits);
    if !kexact || !vexact {
        warnings.push("Неизвестный тип KV-кэша — размер оценён приблизительно (настройте в Настройках → типы кэша)".into());
    }
    if !inp.flash_attn && (inp.cache_v != "f16" && inp.cache_v != "bf16" && inp.cache_v != "f32" && !inp.cache_v.is_empty()) {
        warnings.push("Квантованный V-кэш требует Flash Attention".into());
    }
    let parallel = inp.parallel.max(1);
    let mut kv_per_token = 0.0;
    for i in 0..nl {
        let hkv = info.n_head_kv.get(i).copied().unwrap_or(info.n_head);
        let (k_el, v_el) = if let Some(r) = info.kv_lora_rank {
            let rope = info.rope_dim.unwrap_or(64);
            (r + rope, if inp.flash_attn { 0 } else { r })
        } else {
            (hkv * info.head_dim_k, hkv * info.head_dim_v)
        };
        let per_tok = (k_el as f64 * kb + v_el as f64 * vb) / 8.0;
        let cells = if is_swa_layer(info, i) && !inp.swa_full {
            (info.sliding_window.unwrap_or(n_ctx) * parallel + ubatch).min(n_ctx)
        } else {
            n_ctx
        };
        let mut bytes = (per_tok * cells as f64) as u64;
        if hkv == 0 && info.ssm_d_state.is_some() {
            // recurrent state per sequence (f32)
            let di = info.ssm_d_inner.unwrap_or(info.n_embd * 2);
            let ds = info.ssm_d_state.unwrap_or(16);
            let dc = info.ssm_d_conv.unwrap_or(4);
            let ng = info.ssm_n_group.unwrap_or(1);
            bytes = ((dc.saturating_sub(1)) * (di + 2 * ng * ds) + ds * di) * 4 * parallel;
        } else {
            kv_per_token += per_tok;
        }
        match (layer_dev[i], inp.no_kv_offload) {
            (Some(d), false) => dev[d].kv += bytes,
            _ => cpu.kv += bytes,
        }
    }

    // ---- compute buffers (heuristic, calibrated by compute_coef)
    let coef = if inp.compute_coef > 0.0 { inp.compute_coef } else { 1.0 };
    let f = 4u64;
    let logits = ubatch * info.n_vocab.max(32000) * f;
    let kq = if inp.flash_attn { ubatch * info.n_head * 256 * f } else { ubatch * n_ctx * info.n_head.max(1) * f };
    let act = ubatch * (info.n_embd * 4 + info.n_ff.max(info.n_embd * 3) * 2) * f;
    for d in 0..ndev {
        if layers_on[d] == 0 && output_dev != Some(d) && dev[d].weights == 0 {
            continue;
        }
        let mut c = act + if layers_on[d] > 0 { kq } else { 0 };
        if output_dev == Some(d) {
            c = (act + logits).max(c);
        }
        dev[d].compute = (c as f64 * coef) as u64;
        dev[d].overhead = inp.gpu_overhead_bytes;
    }
    let cpu_compute = if output_dev.is_none() { act + logits + kq.min(act * 4) } else { act / 2 + ubatch * info.n_embd * f };
    cpu.compute = cpu_compute;
    if let Some(m) = inp.devices.get(inp.main_gpu.min(ndev.saturating_sub(1))) {
        let _ = m;
        if ndev > 0 {
            let mg = inp.main_gpu.min(ndev - 1);
            dev[mg].extra += inp.extra_gpu_bytes;
        }
    } else {
        cpu.extra += inp.extra_gpu_bytes;
    }

    let fit_of = |need: u64, free: u64, margin: u64| -> Fit {
        let avail = free.saturating_sub(margin);
        if need as f64 <= avail as f64 * 0.9 {
            Fit::Good
        } else if need <= avail {
            Fit::Tight
        } else {
            Fit::No
        }
    };
    let devices: Vec<DeviceEstimate> = inp
        .devices
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let u = dev[i].clone();
            let need = u.total();
            DeviceEstimate {
                id: d.id.clone(),
                name: d.name.clone(),
                total: d.total_bytes,
                free: d.free_bytes,
                layers: layers_on[i] + if output_dev == Some(i) { 1 } else { 0 },
                fit: if need == 0 { Fit::Good } else { fit_of(need, d.free_bytes, inp.margin_bytes) },
                usage: u,
            }
        })
        .collect();
    let cpu_total = cpu.total();
    let cpu_fit = if inp.ram_free_bytes == 0 { Fit::Good } else { fit_of(cpu_total, inp.ram_free_bytes, 0) };
    if !inp.mmap && cpu.weights > 0 {
        // without mmap weights are copied into RAM and the page cache may hold another copy while loading
    }
    let worst = devices
        .iter()
        .map(|d| d.fit.clone())
        .chain(std::iter::once(cpu_fit.clone()))
        .max_by_key(|f| match f {
            Fit::Good => 0,
            Fit::Tight => 1,
            Fit::No => 2,
        })
        .unwrap_or(Fit::Good);
    Estimate {
        gpu_layers: ngl as u64,
        n_layers: nl as u64,
        output_on_gpu: output_dev.is_some(),
        kv_per_token_bytes: kv_per_token,
        devices,
        cpu,
        cpu_total,
        ram_free: inp.ram_free_bytes,
        cpu_fit,
        fit: worst,
        warnings,
        moe_vram_pct: None,
        disk_bytes: 0,
        disk_experts: 0,
        disk_lookup: 0,
        vram_core: 0,
        vram_experts: 0,
        ram_experts: 0,
        ram_lookup: 0,
        is_strata: false,
    }
}

/// MoE-aware VRAM / RAM / SSD estimator for RustingStrata.
pub fn estimate_strata(info: &ModelInfo, tensors: &[TensorLite], file_size: u64, inp: &MemInput) -> Estimate {
    let mut warnings = vec![];
    let tensors = tensors_or_synth(info, tensors, file_size);
    let nl = info.n_layers as usize;
    let ndev = inp.devices.len();
    let n_ctx = if inp.n_ctx == 0 { info.ctx_max.unwrap_or(4096) } else { inp.n_ctx };
    if let Some(m) = info.ctx_max {
        if n_ctx > m {
            warnings.push(format!("Контекст {n_ctx} больше обученного ({m})"));
        }
    }

    let wb = classify_tensors(&tensors);

    let (kb, kexact) = cache_bits(&inp.cache_k, &inp.custom_cache_bits);
    let (vb, vexact) = cache_bits(&inp.cache_v, &inp.custom_cache_bits);
    if !kexact || !vexact {
        warnings.push("Неизвестный тип KV-кэша — размер оценён приблизительно".into());
    }
    let parallel = inp.parallel.max(1);
    let mut kv_bytes = 0u64;
    let mut kv_per_token = 0.0f64;
    for i in 0..nl {
        let hkv = info.n_head_kv.get(i).copied().unwrap_or(info.n_head);
        let (k_el, v_el) = if let Some(r) = info.kv_lora_rank {
            let rope = info.rope_dim.unwrap_or(64);
            (r + rope, 0)
        } else {
            (hkv * info.head_dim_k, hkv * info.head_dim_v)
        };
        let per_tok = (k_el as f64 * kb + v_el as f64 * vb) / 8.0;
        let cells = if is_swa_layer(info, i) {
            (info.sliding_window.unwrap_or(n_ctx) * parallel).min(n_ctx * parallel)
        } else {
            n_ctx * parallel
        };
        if hkv == 0 && info.ssm_d_state.is_some() {
            let di = info.ssm_d_inner.unwrap_or(info.n_embd * 2);
            let ds = info.ssm_d_state.unwrap_or(16);
            let dc = info.ssm_d_conv.unwrap_or(4);
            let ng = info.ssm_n_group.unwrap_or(1);
            kv_bytes += ((dc.saturating_sub(1)) * (di + 2 * ng * ds) + ds * di) * 4 * parallel;
        } else {
            kv_per_token += per_tok;
            kv_bytes += (per_tok * cells as f64) as u64;
        }
    }

    let coef = if inp.compute_coef > 0.0 { inp.compute_coef } else { 1.0 };
    let chunk = if inp.strata_chunk > 0 { inp.strata_chunk } else { 2048 };
    let base_scratch = ((chunk.min(8192) * (info.n_embd.max(2048) * 6 + info.n_ff.max(info.n_embd * 3) * 2) * 4) as f64)
        .clamp(256.0 * MIB, 2048.0 * MIB);
    let compute_total = (base_scratch * coef) as u64;
    let margin = inp.strata_vram_margin_bytes.unwrap_or(inp.margin_bytes);

    let kv_on_cpu = info.arch.eq_ignore_ascii_case("gemma4");
    let vram_kv = if kv_on_cpu { 0 } else { kv_bytes };
    let ram_kv = (if kv_on_cpu { kv_bytes } else { 0 }) + inp.strata_cache_ram_bytes;

    const ARENA_HEADROOM: u64 = 6 << 30;
    let total_file = file_size.max(wb.core + wb.experts + wb.lookup);
    let arena_ok = inp.strata_arena && (inp.ram_free_bytes == 0 || total_file.saturating_add(ARENA_HEADROOM) <= inp.ram_free_bytes);
    if inp.strata_arena && !arena_ok {
        warnings.push("Недостаточно свободной RAM для --arena (нужен размер файла + 6 ГиБ) — RustingStrata переключится на mmap".into());
    }

    let fit_of = |need: u64, free: u64, m: u64| -> Fit {
        let avail = free.saturating_sub(m);
        if need as f64 <= avail as f64 * 0.9 {
            Fit::Good
        } else if need <= avail {
            Fit::Tight
        } else {
            Fit::No
        }
    };

    if !inp.strata_gpu || ndev == 0 {
        let mut cpu = Usage::default();
        cpu.kv = kv_bytes + inp.strata_cache_ram_bytes;
        cpu.compute = compute_total;
        cpu.extra = inp.extra_gpu_bytes;

        let (ram_experts, ram_lookup, disk_experts, disk_lookup, disk_bytes) = if arena_ok {
            cpu.weights = total_file;
            (wb.experts, wb.lookup, 0u64, 0u64, 0u64)
        } else if inp.ram_free_bytes > 0 {
            let ram_os_reserve = if inp.ram_free_bytes > (2 << 30) { 1 << 30 } else { 0 };
            let ram_for_weights = inp.ram_free_bytes.saturating_sub(cpu.kv + cpu.compute + cpu.extra + ram_os_reserve);
            let ram_core = wb.core.min(ram_for_weights);
            let rem1 = ram_for_weights.saturating_sub(ram_core);
            let ram_exp = wb.experts.min(rem1);
            let rem2 = rem1.saturating_sub(ram_exp);
            let ram_lkp = wb.lookup.min(rem2);
            let disk_core = wb.core.saturating_sub(ram_core);
            let disk_exp = wb.experts.saturating_sub(ram_exp) + disk_core;
            let disk_lkp = wb.lookup.saturating_sub(ram_lkp);
            let disk_tot = disk_exp + disk_lkp;
            cpu.weights = ram_core + ram_exp + ram_lkp;
            (ram_exp, ram_lkp, disk_exp, disk_lkp, disk_tot)
        } else {
            cpu.weights = wb.core + wb.experts + wb.lookup;
            (wb.experts, wb.lookup, 0u64, 0u64, 0u64)
        };

        let cpu_total = cpu.total();
        let cpu_fit = if disk_bytes > 0 {
            Fit::Tight
        } else if inp.ram_free_bytes == 0 {
            Fit::Good
        } else if cpu.kv + cpu.compute + cpu.extra > inp.ram_free_bytes {
            Fit::No
        } else {
            match fit_of(cpu_total, inp.ram_free_bytes, 0) {
                Fit::Good => Fit::Good,
                Fit::Tight | Fit::No => Fit::Tight,
            }
        };
        let devices = inp
            .devices
            .iter()
            .map(|d| DeviceEstimate {
                id: d.id.clone(),
                name: d.name.clone(),
                usage: Usage::default(),
                total: d.total_bytes,
                free: d.free_bytes,
                layers: 0,
                fit: Fit::Good,
            })
            .collect();
        return Estimate {
            devices,
            cpu,
            cpu_total,
            ram_free: inp.ram_free_bytes,
            cpu_fit: cpu_fit.clone(),
            gpu_layers: 0,
            n_layers: nl as u64,
            output_on_gpu: false,
            kv_per_token_bytes: kv_per_token,
            fit: cpu_fit,
            warnings,
            moe_vram_pct: if wb.experts > 0 { Some(0.0) } else { None },
            disk_bytes,
            disk_experts,
            disk_lookup,
            vram_core: 0,
            vram_experts: 0,
            ram_experts,
            ram_lookup,
            is_strata: true,
        };
    }

    let total_free: f64 = inp.devices.iter().map(|d| d.free_bytes.max(1) as f64).sum::<f64>().max(1.0);
    let mut dev = vec![Usage::default(); ndev];
    let mut mandatory = vec![0u64; ndev];
    let mut headroom = vec![0u64; ndev];

    for (i, d) in inp.devices.iter().enumerate() {
        let share = d.free_bytes.max(1) as f64 / total_free;
        dev[i].weights = (wb.core as f64 * share) as u64;
        dev[i].kv = (vram_kv as f64 * share) as u64;
        dev[i].compute = (compute_total as f64 * share) as u64;
        dev[i].overhead = inp.gpu_overhead_bytes;
        dev[i].extra = (inp.extra_gpu_bytes as f64 * share) as u64;
        mandatory[i] = dev[i].total();
        let avail = d.free_bytes.saturating_sub(margin);
        headroom[i] = avail.saturating_sub(mandatory[i]);
    }

    let total_headroom: u64 = headroom.iter().sum();
    let cached = wb.experts.min(total_headroom);
    if total_headroom > 0 && cached > 0 {
        let mut remaining = cached;
        for i in 0..ndev {
            let add = if i + 1 == ndev {
                remaining.min(headroom[i])
            } else {
                (((cached as f64) * (headroom[i] as f64 / total_headroom as f64)) as u64).min(headroom[i]).min(remaining)
            };
            dev[i].weights += add;
            remaining = remaining.saturating_sub(add);
        }
    }
    let vram_core = wb.core;
    let vram_experts = cached;
    let moe_vram_pct = if wb.experts > 0 {
        Some(((cached as f64 / wb.experts as f64) * 100.0).clamp(0.0, 100.0) as f32)
    } else {
        None
    };

    let overflow_experts = wb.experts.saturating_sub(cached);
    let mut cpu = Usage::default();
    cpu.kv = ram_kv;
    cpu.compute = (64.0 * MIB) as u64;

    let (ram_experts, ram_lookup, disk_experts, disk_lookup, disk_bytes) = if arena_ok {
        cpu.weights = total_file;
        (overflow_experts, wb.lookup, 0u64, 0u64, 0u64)
    } else if inp.ram_free_bytes > 0 {
        let ram_os_reserve = if inp.ram_free_bytes > (2 << 30) { 1 << 30 } else { 0 };
        let ram_for_weights = inp.ram_free_bytes.saturating_sub(cpu.kv + cpu.compute + ram_os_reserve);
        let ram_exp = overflow_experts.min(ram_for_weights);
        let rem = ram_for_weights.saturating_sub(ram_exp);
        let ram_lkp = wb.lookup.min(rem);
        let disk_exp = overflow_experts.saturating_sub(ram_exp);
        let disk_lkp = wb.lookup.saturating_sub(ram_lkp);
        let disk_tot = disk_exp + disk_lkp;
        cpu.weights = ram_exp + ram_lkp;
        (ram_exp, ram_lkp, disk_exp, disk_lkp, disk_tot)
    } else {
        cpu.weights = overflow_experts + wb.lookup;
        (overflow_experts, wb.lookup, 0u64, 0u64, 0u64)
    };

    let mut any_mandatory_overflow = false;
    let devices: Vec<DeviceEstimate> = inp
        .devices
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let avail = d.free_bytes.saturating_sub(margin);
            let mut f = if mandatory[i] > avail {
                any_mandatory_overflow = true;
                Fit::No
            } else if mandatory[i] as f64 > avail as f64 * 0.9 {
                Fit::Tight
            } else {
                Fit::Good
            };
            if f == Fit::Good && moe_vram_pct.is_some_and(|p| p < 25.0) {
                f = Fit::Tight;
            }
            DeviceEstimate {
                id: d.id.clone(),
                name: d.name.clone(),
                usage: dev[i].clone(),
                total: d.total_bytes,
                free: d.free_bytes,
                layers: if i == 0 { nl as u64 } else { 0 },
                fit: f,
            }
        })
        .collect();

    if any_mandatory_overflow {
        warnings.push("Не хватает VRAM для базовых весов и KV-кэша: уменьшите --ctx или квантуйте --kv (q8 / turbo4)".into());
    }

    let cpu_total = cpu.total();
    let cpu_fit = if disk_bytes > 0 {
        Fit::Tight
    } else if inp.ram_free_bytes == 0 {
        Fit::Good
    } else if cpu.kv + cpu.compute > inp.ram_free_bytes {
        Fit::No
    } else {
        match fit_of(cpu_total, inp.ram_free_bytes, 0) {
            Fit::Good => Fit::Good,
            Fit::Tight | Fit::No => Fit::Tight,
        }
    };
    let fit = if any_mandatory_overflow {
        Fit::No
    } else if disk_bytes > 0 || devices.iter().any(|d| d.fit == Fit::Tight) || cpu_fit == Fit::Tight {
        Fit::Tight
    } else {
        Fit::Good
    };

    Estimate {
        devices,
        cpu,
        cpu_total,
        ram_free: inp.ram_free_bytes,
        cpu_fit,
        gpu_layers: nl as u64,
        n_layers: nl as u64,
        output_on_gpu: true,
        kv_per_token_bytes: kv_per_token,
        fit,
        warnings,
        moe_vram_pct,
        disk_bytes,
        disk_experts,
        disk_lookup,
        vram_core,
        vram_experts,
        ram_experts,
        ram_lookup,
        is_strata: true,
    }
}

/// Max context (multiple of 256) that fits for RustingStrata.
pub fn autofit_strata_ctx(info: &ModelInfo, t: &[TensorLite], size: u64, inp: &MemInput) -> u64 {
    let max = info.ctx_max.unwrap_or(131072).max(512);
    let check = |c: u64| {
        let mut i = inp.clone();
        i.n_ctx = c;
        fits(&estimate_strata(info, t, size, &i))
    };
    if check(max) {
        return max;
    }
    let (mut lo, mut hi) = (0u64, max / 256);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if check(mid * 256) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo * 256
}

/// Suggest quantized KV cache type ("q8" or "turbo4") for RustingStrata if f16 overflows or leaves <50% MoE experts in VRAM.
pub fn autofit_strata_kv(info: &ModelInfo, t: &[TensorLite], size: u64, inp: &MemInput) -> Option<String> {
    let cur = estimate_strata(info, t, size, inp);
    let needs_help = cur.fit == Fit::No || cur.moe_vram_pct.is_some_and(|p| p < 50.0);
    if !needs_help {
        return None;
    }
    for cand in ["q8", "turbo4"] {
        if inp.cache_k.eq_ignore_ascii_case(cand) && inp.cache_v.eq_ignore_ascii_case(cand) {
            continue;
        }
        let mut i = inp.clone();
        i.cache_k = cand.into();
        i.cache_v = cand.into();
        let e = estimate_strata(info, t, size, &i);
        if e.fit != Fit::No && (e.moe_vram_pct.is_none() || e.moe_vram_pct.unwrap_or(0.0) >= 50.0 || cand == "turbo4") {
            return Some(cand.into());
        }
    }
    None
}

fn fits(e: &Estimate) -> bool {
    e.fit != Fit::No
}

/// Max number of GPU layers that fits.
pub fn autofit_ngl(info: &ModelInfo, t: &[TensorLite], size: u64, inp: &MemInput) -> i64 {
    let (mut lo, mut hi) = (0i64, info.n_layers as i64 + 1);
    let check = |n: i64| {
        let mut i = inp.clone();
        i.n_gpu_layers = Some(n);
        fits(&estimate(info, t, size, &i))
    };
    if check(hi) {
        return hi;
    }
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if check(mid) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// Max context (multiple of 256) that fits with current settings.
pub fn autofit_ctx(info: &ModelInfo, t: &[TensorLite], size: u64, inp: &MemInput) -> u64 {
    let max = info.ctx_max.unwrap_or(131072).max(512);
    let check = |c: u64| {
        let mut i = inp.clone();
        i.n_ctx = c;
        fits(&estimate(info, t, size, &i))
    };
    if check(max) {
        return max;
    }
    let (mut lo, mut hi) = (0u64, max / 256);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if check(mid * 256) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo * 256
}

/// Min `--n-cpu-moe` that makes a MoE model fit with all layers on GPU.
pub fn autofit_ncpumoe(info: &ModelInfo, t: &[TensorLite], size: u64, inp: &MemInput) -> Option<u64> {
    if info.n_expert == 0 {
        return None;
    }
    let mut base = inp.clone();
    base.n_gpu_layers = None;
    base.cpu_moe = false;
    for n in 0..=info.n_layers {
        let mut i = base.clone();
        i.n_cpu_moe = n;
        if fits(&estimate(info, t, size, &i)) {
            return Some(n);
        }
    }
    None
}

/// Tensor split proportional to free memory.
pub fn autofit_split(inp: &MemInput) -> Vec<f64> {
    let s: f64 = inp.devices.iter().map(|d| d.free_bytes as f64).sum::<f64>().max(1.0);
    inp.devices.iter().map(|d| ((d.free_bytes as f64 / s) * 100.0).round() / 100.0).collect()
}

pub fn mib(b: u64) -> f64 {
    b as f64 / MIB
}

#[cfg(test)]
mod tests {
    use super::*;

    fn llama8b() -> (ModelInfo, Vec<TensorLite>) {
        let info = ModelInfo {
            arch: "llama".into(),
            n_layers: 32,
            n_embd: 4096,
            n_ff: 14336,
            n_head: 32,
            n_head_kv: vec![8; 32],
            head_dim_k: 128,
            head_dim_v: 128,
            n_vocab: 128256,
            ctx_max: Some(131072),
            ..Default::default()
        };
        let mut t = vec![TensorLite { n: "token_embd.weight".into(), b: 280 << 20 }, TensorLite { n: "output.weight".into(), b: 410 << 20 }];
        for i in 0..32 {
            t.push(TensorLite { n: format!("blk.{i}.attn_q.weight"), b: 140 << 20 });
        }
        (info, t)
    }

    fn inp(free_gib: u64) -> MemInput {
        MemInput {
            n_ctx: 8192,
            n_batch: 2048,
            n_ubatch: 512,
            cache_k: "f16".into(),
            cache_v: "f16".into(),
            flash_attn: true,
            parallel: 1,
            devices: vec![DeviceSlot { id: "CUDA0".into(), name: "GPU".into(), total_bytes: 24 << 30, free_bytes: free_gib << 30 }],
            gpu_overhead_bytes: 400 << 20,
            margin_bytes: 256 << 20,
            mmap: true,
            ..Default::default()
        }
    }

    #[test]
    fn kv_size_llama8b() {
        let (info, t) = llama8b();
        let e = estimate(&info, &t, 0, &inp(24));
        // 8192 ctx * 32 layers * 8 heads * 128 * 2 (k+v) * 2 bytes = 1 GiB
        assert_eq!(e.devices[0].usage.kv, 1 << 30);
        assert_eq!(e.devices[0].layers, 33);
        assert!(e.output_on_gpu);
        assert_eq!(e.cpu.weights, 280 << 20);
        assert_eq!(e.fit, Fit::Good);
    }

    #[test]
    fn autofit() {
        let (info, t) = llama8b();
        let small = inp(3);
        let n = autofit_ngl(&info, &t, 0, &small);
        assert!(n > 0 && n < 33, "ngl {n}");
        let c = autofit_ctx(&info, &t, 0, &inp(8));
        assert!(c >= 8192 && c < 131072, "ctx {c}");
        let mut q8 = inp(8);
        q8.cache_k = "q8_0".into();
        q8.cache_v = "q8_0".into();
        assert!(autofit_ctx(&info, &t, 0, &q8) > c);
    }

    #[test]
    fn split_two_gpus() {
        let (info, t) = llama8b();
        let mut i = inp(24);
        i.devices.push(DeviceSlot { id: "CUDA1".into(), name: "GPU2".into(), total_bytes: 12 << 30, free_bytes: 12 << 30 });
        i.tensor_split = vec![1.0, 1.0];
        let e = estimate(&info, &t, 0, &i);
        assert_eq!(e.devices[0].layers + e.devices[1].layers, 33);
        assert!(e.devices[1].usage.compute > 0);
    }

    #[test]
    fn cpu_moe_override() {
        let (mut info, mut t) = llama8b();
        info.n_expert = 8;
        for i in 0..32 {
            t.push(TensorLite { n: format!("blk.{i}.ffn_up_exps.weight"), b: 100 << 20 });
        }
        let mut i = inp(24);
        i.n_cpu_moe = 10;
        let e = estimate(&info, &t, 0, &i);
        assert_eq!(e.cpu.weights, (280 << 20) + 10 * (100 << 20));
        i.n_cpu_moe = 0;
        i.override_tensor = vec![(r"blk\.(0|1)\.ffn_.*_exps".into(), "CPU".into())];
        let e = estimate(&info, &t, 0, &i);
        assert_eq!(e.cpu.weights, (280 << 20) + 2 * (100 << 20));
    }

    #[test]
    fn strata_moe_estimate_and_autofit() {
        let (mut info, mut t) = llama8b();
        info.n_expert = 64;
        // 32 layers * 512 MiB = 16 GiB experts; non-experts ~5.15 GiB
        for i in 0..32 {
            t.push(TensorLite { n: format!("blk.{i}.ffn_up_exps.weight"), b: 512 << 20 });
        }
        let mut i = inp(16);
        i.strata_gpu = true;
        i.strata_vram_margin_bytes = Some(512 << 20);
        i.strata_cache_ram_bytes = 4096 << 20;
        let e = estimate_strata(&info, &t, 0, &i);
        // Non-expert (~5.15G) + KV (1G) + compute (0.5G) + overhead (0.4G) = ~7.05G < 15.5G -> fits, partial MoE in VRAM
        assert_ne!(e.fit, Fit::No);
        let pct = e.moe_vram_pct.expect("moe_vram_pct should be Some");
        assert!(pct > 30.0 && pct < 80.0, "unexpected moe_vram_pct={pct}");
        assert!(e.cpu.weights > 0, "overflow experts should spill to CPU");
        assert_eq!(e.cpu.kv, 4096 << 20);

        // Overflow non-expert + KV when VRAM is too small
        let mut tiny = i.clone();
        tiny.devices[0].free_bytes = 6 << 30;
        tiny.n_ctx = 32768;
        let e_no = estimate_strata(&info, &t, 0, &tiny);
        assert_eq!(e_no.fit, Fit::No);
        assert!(!e_no.warnings.is_empty());

        // Autofit ctx on 8 GiB VRAM
        let mut med = i.clone();
        med.devices[0].free_bytes = 8 << 30;
        med.n_ctx = 65536;
        let max_ctx = autofit_strata_ctx(&info, &t, 0, &med);
        assert!(max_ctx >= 4096 && max_ctx < 65536, "max_ctx={max_ctx}");

        // Autofit KV when f16 leaves <50% experts in VRAM
        let mut low_moe = i.clone();
        low_moe.devices[0].free_bytes = 12 << 30;
        low_moe.n_ctx = 32768;
        let kv = autofit_strata_kv(&info, &t, 0, &low_moe);
        assert!(matches!(kv.as_deref(), Some("q8") | Some("turbo4")), "kv={kv:?}");
    }

    #[test]
    fn strata_qwen4exp_lookup_and_nvme_spill() {
        let (mut info, mut t) = llama8b();
        info.arch = "qwen4exp".into();
        info.n_expert = 128;
        // Large host-resident lookup table (12 GiB) + 32 GiB MoE experts
        t.push(TensorLite { n: "per_layer_token_embd.weight".into(), b: 12 << 30 });
        for i in 0..32 {
            t.push(TensorLite { n: format!("blk.{i}.ffn_up_exps.weight"), b: 1 << 30 });
        }
        let wb = classify_tensors(&t);
        assert!(wb.lookup >= (12 << 30) + (280 << 20));
        assert_eq!(wb.experts, 32 << 30);

        let mut i = inp(16);
        i.strata_gpu = true;
        i.strata_vram_margin_bytes = Some(512 << 20);
        i.strata_cache_ram_bytes = 4096 << 20;
        i.ram_free_bytes = 24 << 30;
        let e = estimate_strata(&info, &t, 0, &i);
        assert!(e.is_strata);
        assert_eq!(e.fit, Fit::Tight);
        assert!(e.disk_bytes > 0, "expected NVMe spill when model > VRAM + RAM");
        assert_eq!(e.disk_bytes, e.disk_experts + e.disk_lookup);
        assert_eq!(e.vram_core, wb.core);
        assert!(e.vram_core < (6 << 30), "per_layer_token_embd must not inflate vram_core");
    }

    #[test]
    fn strata_mandatory_vram_oom() {
        let (info, t) = llama8b();
        let mut i = inp(4);
        i.strata_gpu = true;
        i.strata_vram_margin_bytes = Some(512 << 20);
        i.n_ctx = 16384;
        let e = estimate_strata(&info, &t, 0, &i);
        assert!(e.is_strata);
        assert_eq!(e.fit, Fit::No);
        assert!(!e.warnings.is_empty());
    }

    #[test]
    fn strata_arena_insufficient_ram_warns_no_oom() {
        let (mut info, mut t) = llama8b();
        info.n_expert = 64;
        for i in 0..32 {
            t.push(TensorLite { n: format!("blk.{i}.ffn_up_exps.weight"), b: 512 << 20 });
        }
        let mut i = inp(16);
        i.strata_gpu = true;
        i.strata_arena = true;
        i.ram_free_bytes = 20 << 30; // file ~21 GiB + 6 GiB > 20 GiB
        let e = estimate_strata(&info, &t, 21 << 30, &i);
        assert!(e.warnings.iter().any(|w| w.contains("--arena")), "warnings={:?}", e.warnings);
        assert_ne!(e.fit, Fit::No);
    }

    #[test]
    fn strata_gemma4_kv_in_ram() {
        let (mut info, t) = llama8b();
        info.arch = "gemma4".into();
        let mut i = inp(16);
        i.strata_gpu = true;
        i.strata_cache_ram_bytes = 2048 << 20;
        let e = estimate_strata(&info, &t, 0, &i);
        assert_eq!(e.devices[0].usage.kv, 0, "gemma4 KV should reside in RAM");
        assert!(e.cpu.kv >= (1 << 30) + (2048 << 20), "cpu.kv={}", e.cpu.kv);
    }
}
