//! The headers of an H.264 video, read the way the graphics card's decoder wants them: the films are made so when H.265 is missing.
use super::{headers::Bits, vk_sys::*};
/// The two headers of a video, its size in points, and how many pictures the decoder keeps, the one in hand included.
#[derive(Default)]
pub struct Headers { pub sps: StdVideoH264SequenceParameterSet, pub pps: StdVideoH264PictureParameterSet, pub w: u32, pub h: u32, pub slots: u32 }
unsafe impl Send for Headers {}
/// What the start of a picture says. `number`: its place in its group, on a few bits; `low`: the low part of its place on the screen; `bottom`: how much later its odd lines come.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Picture { pub key: bool, pub number: u32, pub group: u32, pub low: u32, pub bottom: i32 }
/// None: a kind of video this program does not make.
pub fn read(d: &[u8]) -> Option<Box<Headers>> {
    let mut h = Box::<Headers>::default(); let mut seen = 0; let d = &d[..d.len().min(4096)]; let mut starts: Vec<usize> = (0..d.len().saturating_sub(4)).filter(|i| d[*i..].starts_with(&[0, 0, 1])).collect(); starts.push(d.len());
    for u in starts.windows(2) {
        let mut end = u[1]; while end > u[0] + 4 && d[end - 1] == 0 { end -= 1; } let unit = &d[u[0] + 3..end]; let mut b = Bits::new(&unit[1..]);
        match unit[0] & 31 { 7 => { h.sps(&mut b)?; seen |= 1; } 8 => { h.pps(&mut b)?; seen |= 2; } _ => continue } if b.over() { return None; } if seen == 3 { return (h.pps.seq_parameter_set_id == h.sps.seq_parameter_set_id).then_some(h); }
    } None
}
impl Headers {
    fn sps(&mut self, b: &mut Bits) -> Option<()> {
        use StdVideoH264SpsFlags as F; let s = &mut self.sps; let mut f = 0; s.profile_idc = b.n(8) as i32; for bit in [F::constraint_set0_flag, F::constraint_set1_flag, F::constraint_set2_flag, F::constraint_set3_flag, F::constraint_set4_flag, F::constraint_set5_flag] { if b.on() { f |= bit; } } b.n(2);
        let level = b.n(8); s.level_idc = [10, 11, 12, 13, 20, 21, 22, 30, 31, 32, 40, 41, 42, 50, 51, 52, 60, 61, 62].iter().position(|x| *x == level)? as i32; s.seq_parameter_set_id = b.ue() as u8; s.chroma_format_idc = 1;
        match s.profile_idc { 66 | 77 => {} 100 => { if (b.ue(), b.ue(), b.ue()) != (1, 0, 0) || b.on() || b.on() { return None; } } _ => return None } // colour at half size, eight bits, no lists of weights
        s.log2_max_frame_num_minus4 = b.ue() as u8; s.pic_order_cnt_type = b.ue() as i32; match s.pic_order_cnt_type { 0 => s.log2_max_pic_order_cnt_lsb_minus4 = b.ue() as u8, 2 => {} _ => return None } if s.log2_max_frame_num_minus4 > 12 || s.log2_max_pic_order_cnt_lsb_minus4 > 12 { return None; }
        s.max_num_ref_frames = b.ue() as u8; if s.max_num_ref_frames > 16 { return None; } if b.on() { f |= F::gaps_in_frame_num_value_allowed_flag; } s.pic_width_in_mbs_minus1 = b.ue(); s.pic_height_in_map_units_minus1 = b.ue(); if !b.on() { return None; } f |= F::frame_mbs_only_flag; // whole pictures, never one line out of two
        if b.on() { f |= F::direct_8x8_inference_flag; } if b.on() { return None; } // the films' size needs no cutting. What follows (shape of the points, timing) does not matter to decoding
        s.flags.bits = f; (self.w, self.h) = ((s.pic_width_in_mbs_minus1.min(1023) + 1) * 16, (s.pic_height_in_map_units_minus1.min(1023) + 1) * 16); self.slots = (s.max_num_ref_frames as u32).max(1) + 1; Some(())
    }
    fn pps(&mut self, b: &mut Bits) -> Option<()> {
        use StdVideoH264PpsFlags as F; let p = &mut self.pps; let mut f = 0; p.pic_parameter_set_id = b.ue() as u8; p.seq_parameter_set_id = b.ue() as u8; if b.on() { f |= F::entropy_coding_mode_flag; } if b.on() { f |= F::bottom_field_pic_order_in_frame_present_flag; } if b.ue() != 0 { return None; }
        p.num_ref_idx_l0_default_active_minus1 = b.ue() as u8; p.num_ref_idx_l1_default_active_minus1 = b.ue() as u8; if b.on() { f |= F::weighted_pred_flag; } p.weighted_bipred_idc = b.n(2) as i32; p.pic_init_qp_minus26 = b.se() as i8; p.pic_init_qs_minus26 = b.se() as i8; p.chroma_qp_index_offset = b.se() as i8;
        for bit in [F::deblocking_filter_control_present_flag, F::constrained_intra_pred_flag, F::redundant_pic_cnt_present_flag] { if b.on() { f |= bit; } }
        p.second_chroma_qp_index_offset = p.chroma_qp_index_offset; if b.more() { if b.on() { f |= F::transform_8x8_mode_flag; } if b.on() { return None; } p.second_chroma_qp_index_offset = b.se() as i8; } p.flags.bits = f; Some(())
    }
    /// Reads the start of a picture (`unit`: from its start code). None if it is not what this program makes: each one refers to those before, and is referred to.
    pub fn picture(&self, unit: &[u8]) -> Option<Picture> {
        let u = unit.get(3..unit.len().min(64))?; let kind = u[0] & 31; if !matches!(kind, 1 | 5) || u[0] >> 5 & 3 == 0 { return None; } let mut b = Bits::new(&u[1..]); if b.ue() != 0 || !matches!(b.ue() % 5, 0 | 2) || b.ue() != self.pps.pic_parameter_set_id as u32 { return None; }
        let mut p = Picture { key: kind == 5, number: b.n(self.sps.log2_max_frame_num_minus4 as u32 + 4), ..Default::default() }; if p.key { p.group = b.ue(); }
        if self.sps.pic_order_cnt_type == 0 { p.low = b.n(self.sps.log2_max_pic_order_cnt_lsb_minus4 as u32 + 4); if self.pps.flags.bits & StdVideoH264PpsFlags::bottom_field_pic_order_in_frame_present_flag != 0 { p.bottom = b.se(); } } (!b.over()).then_some(p)
    }
    /// The place on the screen of picture `n` of its group, from what it says and the place of the one before.
    pub fn place(&self, p: &Picture, n: u32, before: i32) -> i32 {
        if p.key { return p.low as i32; } if self.sps.pic_order_cnt_type != 0 { return n as i32 * 2; } let all = 1i32 << (self.sps.log2_max_pic_order_cnt_lsb_minus4 + 4); let (old, low) = (before & (all - 1), p.low as i32); let high = before - old;
        high + low + if low < old && old - low >= all / 2 { all } else if low > old && low - old > all / 2 { -all } else { 0 }
    }
    /// How many numbers there are before they start again.
    pub fn numbers(&self) -> u32 { 16 << self.sps.log2_max_frame_num_minus4 }
}
