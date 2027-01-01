//! The headers of an H.265 video, read the way the graphics card's decoder wants them.
use super::vk_sys::*;
use std::ptr::null;
/// Reads numbers bit by bit, without the bytes inserted to keep start codes unique.
pub(super) struct Bits { d: Vec<u8>, at: usize }
impl Bits {
    pub(super) fn new(unit: &[u8]) -> Bits { let mut d = Vec::with_capacity(unit.len()); let mut zeros = 0; for &b in unit { if zeros >= 2 && b == 3 { zeros = 0; continue; } zeros = if b == 0 { zeros + 1 } else { 0 }; d.push(b); } Bits { d, at: 0 } }
    pub(super) fn n(&mut self, n: u32) -> u32 { let mut v = 0; for _ in 0..n { v = v << 1 | (self.d.get(self.at / 8).copied().unwrap_or(0) >> (7 - self.at % 8) & 1) as u32; self.at += 1; } v }
    pub(super) fn on(&mut self) -> bool { self.n(1) != 0 }
    pub(super) fn ue(&mut self) -> u32 { let mut z = 0; while z < 31 && !self.on() { z += 1; } (1 << z) - 1 + self.n(z) }
    pub(super) fn se(&mut self) -> i32 { let v = self.ue(); if v & 1 != 0 { v.div_ceil(2) as i32 } else { -((v / 2) as i32) } }
    pub(super) fn over(&self) -> bool { self.at > self.d.len() * 8 }
    /// Is there something left before the mark that ends a header?
    pub(super) fn more(&self) -> bool { self.d.iter().rposition(|b| *b != 0).is_some_and(|i| self.at < i * 8 + 7 - self.d[i].trailing_zeros() as usize) }
}
/// Pictures a picture may refer to: which ones, counted from it.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Refs { pub before: Vec<(i32, bool)>, pub after: Vec<(i32, bool)>, pub std: StdRefs, pub bits: u32 }
#[derive(Clone, Copy, Default)]
pub struct StdRefs(pub StdVideoH265ShortTermRefPicSet);
impl PartialEq for StdRefs { fn eq(&self, _: &Self) -> bool { true } }
impl std::fmt::Debug for StdRefs { fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) } }
fn refs(b: &mut Bits, i: usize, sets: &[Refs]) -> Option<Refs> {
    let from = b.at; let mut r = Refs::default(); let s = &mut r.std.0; let guess = i != 0 && b.on();
    if guess {
        s.flags.bits |= StdVideoH265ShortTermRefPicSetFlags::inter_ref_pic_set_prediction_flag; let back = if i == sets.len() { b.ue() + 1 } else { 1 }; s.delta_idx_minus1 = back - 1; let base = sets.get(i.checked_sub(back as usize)?)?;
        let minus = b.on(); let step = b.ue() as i32 + 1; if minus { s.flags.bits |= StdVideoH265ShortTermRefPicSetFlags::delta_rps_sign; } s.abs_delta_rps_minus1 = (step - 1) as u16; let step = if minus { -step } else { step };
        let all: Vec<i32> = base.before.iter().chain(&base.after).map(|x| x.0).chain([0]).collect(); let mut found = vec![];
        for (j, d) in all.iter().enumerate() { let used = b.on(); let keep = used || b.on(); s.used_by_curr_pic_flag |= (used as u16) << j; s.use_delta_flag |= (keep as u16) << j; if keep && d + step != 0 { found.push((d + step, used)); } }
        r.before = found.iter().copied().filter(|x| x.0 < 0).collect(); r.before.sort_by_key(|x| -x.0); r.after = found.into_iter().filter(|x| x.0 > 0).collect(); r.after.sort_by_key(|x| x.0);
    } else {
        let (n, p) = (b.ue(), b.ue()); if n > 16 || p > 16 { return None; } let mut d = 0; for _ in 0..n { d -= b.ue() as i32 + 1; let u = b.on(); r.before.push((d, u)); } d = 0; for _ in 0..p { d += b.ue() as i32 + 1; let u = b.on(); r.after.push((d, u)); }
    }
    s.num_negative_pics = r.before.len() as u8; s.num_positive_pics = r.after.len() as u8; if r.before.len() > 16 || r.after.len() > 16 { return None; }
    let mut last = 0; for (j, x) in r.before.iter().enumerate() { s.delta_poc_s0_minus1[j] = (last - x.0 - 1) as u16; last = x.0; s.used_by_curr_pic_s0_flag |= (x.1 as u16) << j; }
    last = 0; for (j, x) in r.after.iter().enumerate() { s.delta_poc_s1_minus1[j] = (x.0 - last - 1) as u16; last = x.0; s.used_by_curr_pic_s1_flag |= (x.1 as u16) << j; }
    r.bits = (b.at - from) as u32; Some(r)
}
/// The three headers of a video. Boxed: they point at one another.
#[derive(Default)]
pub struct Headers { pub vps: StdVideoH265VideoParameterSet, pub sps: StdVideoH265SequenceParameterSet, pub pps: StdVideoH265PictureParameterSet, level: StdVideoH265ProfileTierLevel, room: StdVideoH265DecPicBufMgr, sets: Vec<StdVideoH265ShortTermRefPicSet>, pub refs: Vec<Refs>, pub w: u32, pub h: u32, pub slots: u32 }
unsafe impl Send for Headers {}
fn level(b: &mut Bits, layers: u32) -> Option<StdVideoH265ProfileTierLevel> {
    use StdVideoH265ProfileTierLevelFlags as F; let mut l = StdVideoH265ProfileTierLevel::default(); b.n(2); let tier = b.on(); l.general_profile_idc = b.n(5) as i32; b.n(32); let f = [b.on(), b.on(), b.on(), b.on()]; b.n(32); b.n(12); let idc = b.n(8);
    for (on, bit) in [(tier, F::general_tier_flag), (f[0], F::general_progressive_source_flag), (f[1], F::general_interlaced_source_flag), (f[2], F::general_non_packed_constraint_flag), (f[3], F::general_frame_only_constraint_flag)] { if on { l.flags.bits |= bit; } }
    l.general_level_idc = [30, 60, 63, 90, 93, 120, 123, 150, 153, 156, 180, 183, 186].iter().position(|x| *x == idc)? as i32; (layers == 0).then_some(l) // no layers in what we make
}
/// None: a kind of video this program does not make.
pub fn read(d: &[u8]) -> Option<Box<Headers>> {
    let mut h = Box::<Headers>::default(); let mut seen = 0; let mut starts: Vec<usize> = (0..d.len().min(4096).saturating_sub(5)).filter(|i| d[*i..].starts_with(&[0, 0, 1])).collect(); starts.push(d.len().min(4096));
    for u in starts.windows(2) { let unit = &d[u[0] + 3..u[1]]; let mut b = Bits::new(&unit[2..]); match unit[0] >> 1 & 63 { 32 => { h.vps(&mut b)?; seen |= 1; } 33 => { h.sps(&mut b)?; seen |= 2; } 34 => { h.pps(&mut b)?; seen |= 4; } _ => continue } if b.over() { return None; } if seen == 7 { break; } }
    if seen != 7 { return None; }
    h.vps.pProfileTierLevel = &h.level; h.vps.pDecPicBufMgr = &h.room; h.sps.pProfileTierLevel = &h.level; h.sps.pDecPicBufMgr = &h.room; h.sets = h.refs.iter().map(|r| r.std.0).collect(); h.sps.pShortTermRefPicSet = if h.sets.is_empty() { null() } else { h.sets.as_ptr() }; Some(h)
}
impl Headers {
    fn depth(&mut self, b: &mut Bits) { b.on(); self.room.max_dec_pic_buffering_minus1[0] = b.ue() as u8; self.room.max_num_reorder_pics[0] = b.ue() as u8; self.room.max_latency_increase_plus1[0] = b.ue(); }
    fn vps(&mut self, b: &mut Bits) -> Option<()> {
        let v = &mut self.vps; v.vps_video_parameter_set_id = b.n(4) as u8; b.n(8); let layers = b.n(3); v.vps_max_sub_layers_minus1 = layers as u8; use StdVideoH265VpsFlags as F; v.flags.bits = F::vps_sub_layer_ordering_info_present_flag; if b.on() { v.flags.bits |= F::vps_temporal_id_nesting_flag; }
        b.n(16); self.level = level(b, layers)?; self.depth(b); Some(())
    }
    fn sps(&mut self, b: &mut Bits) -> Option<()> {
        use StdVideoH265SpsFlags as F; self.sps.sps_video_parameter_set_id = b.n(4) as u8; let layers = b.n(3); let mut f = F::sps_sub_layer_ordering_info_present_flag; if b.on() { f |= F::sps_temporal_id_nesting_flag; } self.level = level(b, layers)?;
        let s = &mut self.sps; s.sps_seq_parameter_set_id = b.ue() as u8; s.chroma_format_idc = b.ue() as i32; if s.chroma_format_idc != 1 { return None; } (self.w, self.h) = (b.ue(), b.ue()); s.pic_width_in_luma_samples = self.w; s.pic_height_in_luma_samples = self.h;
        if b.on() { f |= F::conformance_window_flag; s.conf_win_left_offset = b.ue(); s.conf_win_right_offset = b.ue(); s.conf_win_top_offset = b.ue(); s.conf_win_bottom_offset = b.ue(); }
        s.bit_depth_luma_minus8 = b.ue() as u8; s.bit_depth_chroma_minus8 = b.ue() as u8; if (s.bit_depth_luma_minus8, s.bit_depth_chroma_minus8) != (2, 2) { return None; } s.log2_max_pic_order_cnt_lsb_minus4 = b.ue() as u8;
        self.depth(b); self.slots = self.room.max_dec_pic_buffering_minus1[0] as u32 + 1; if self.room.max_num_reorder_pics[0] != 0 { return None; } let s = &mut self.sps;
        s.log2_min_luma_coding_block_size_minus3 = b.ue() as u8; s.log2_diff_max_min_luma_coding_block_size = b.ue() as u8; s.log2_min_luma_transform_block_size_minus2 = b.ue() as u8; s.log2_diff_max_min_luma_transform_block_size = b.ue() as u8; s.max_transform_hierarchy_depth_inter = b.ue() as u8; s.max_transform_hierarchy_depth_intra = b.ue() as u8;
        if b.on() { return None; } if b.on() { f |= F::amp_enabled_flag; } if b.on() { f |= F::sample_adaptive_offset_enabled_flag; } if b.on() { return None; } // scaling lists, raw blocks: not in what we make
        let n = b.ue() as usize; if n > 64 { return None; } s.num_short_term_ref_pic_sets = n as u8; self.refs.clear(); for i in 0..n { let r = refs(b, i, &self.refs[..i])?; self.refs.push(r); }
        if b.on() { return None; } if b.on() { f |= F::sps_temporal_mvp_enabled_flag; } if b.on() { f |= F::strong_intra_smoothing_enabled_flag; } self.sps.flags.bits = f; Some(()) // what follows (shape of the points, timing) does not matter to decoding
    }
    fn pps(&mut self, b: &mut Bits) -> Option<()> {
        use StdVideoH265PpsFlags as F; let p = &mut self.pps; p.pps_pic_parameter_set_id = b.ue() as u8; p.pps_seq_parameter_set_id = b.ue() as u8; let mut f = 0; let mut flag = |b: &mut Bits, bit: u32| { let on = b.on(); if on { f |= bit; } on };
        flag(b, F::dependent_slice_segments_enabled_flag); flag(b, F::output_flag_present_flag); p.num_extra_slice_header_bits = b.n(3) as u8; flag(b, F::sign_data_hiding_enabled_flag); flag(b, F::cabac_init_present_flag); p.num_ref_idx_l0_default_active_minus1 = b.ue() as u8; p.num_ref_idx_l1_default_active_minus1 = b.ue() as u8;
        p.init_qp_minus26 = b.se() as i8; flag(b, F::constrained_intra_pred_flag); flag(b, F::transform_skip_enabled_flag); if flag(b, F::cu_qp_delta_enabled_flag) { p.diff_cu_qp_delta_depth = b.ue() as u8; } p.pps_cb_qp_offset = b.se() as i8; p.pps_cr_qp_offset = b.se() as i8;
        flag(b, F::pps_slice_chroma_qp_offsets_present_flag); flag(b, F::weighted_pred_flag); flag(b, F::weighted_bipred_flag); flag(b, F::transquant_bypass_enabled_flag); if flag(b, F::tiles_enabled_flag) { return None; } flag(b, F::entropy_coding_sync_enabled_flag); flag(b, F::pps_loop_filter_across_slices_enabled_flag);
        if flag(b, F::deblocking_filter_control_present_flag) { flag(b, F::deblocking_filter_override_enabled_flag); if !flag(b, F::pps_deblocking_filter_disabled_flag) { p.pps_beta_offset_div2 = b.se() as i8; p.pps_tc_offset_div2 = b.se() as i8; } }
        if flag(b, F::pps_scaling_list_data_present_flag) { return None; } flag(b, F::lists_modification_present_flag); p.log2_parallel_merge_level_minus2 = b.ue() as u8; flag(b, F::slice_segment_header_extension_present_flag); if b.on() { return None; } p.flags.bits = f; Some(())
    }
    /// Reads the start of a picture (`unit`: from its start code): its number within its group, and those it refers to.
    pub fn picture(&self, unit: &[u8]) -> Option<Picture> {
        let u = unit.get(3..unit.len().min(200))?; let kind = u[0] >> 1 & 63; let mut b = Bits::new(&u[2..]); if !b.on() { return None; } let key = (16..=23).contains(&kind); if key { b.on(); } b.ue(); b.n(self.pps.num_extra_slice_header_bits as u32); let what = b.ue();
        if self.pps.flags.bits & StdVideoH265PpsFlags::output_flag_present_flag != 0 { b.on(); } let mut p = Picture { key, alone: what == 2, ..Default::default() }; if kind == 19 || kind == 20 { return Some(p); }
        p.count = b.n(self.sps.log2_max_pic_order_cnt_lsb_minus4 as u32 + 4); p.listed = b.on(); let n = self.refs.len();
        p.refs = if p.listed { let i = b.n(if n > 1 { usize::BITS - (n - 1).leading_zeros() } else { 0 }) as usize; self.refs.get(i)?.clone() } else { let r = refs(&mut b, n, &self.refs)?; p.bits = r.bits; if r.std.0.flags.bits & 1 != 0 { let base = &self.refs[n - 1 - r.std.0.delta_idx_minus1 as usize]; p.guessed = (base.before.len() + base.after.len()) as u32; } r }; Some(p)
    }
}
/// `bits`: length of the list when it is written in the picture itself; `guessed`: how long the one it is derived from is.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Picture { pub key: bool, pub alone: bool, pub count: u32, pub listed: bool, pub refs: Refs, pub bits: u32, pub guessed: u32 }
