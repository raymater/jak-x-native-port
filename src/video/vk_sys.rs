//! Written by a script from the system's vulkan_core.h; do not edit.
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, clippy::all)]
use std::ffi::{c_char, c_void};
pub const STD_VIDEO_DECODE_H264_FIELD_ORDER_COUNT_LIST_SIZE: u32 = 2;
pub const STD_VIDEO_DECODE_H265_REF_PIC_SET_LIST_SIZE: u32 = 8;
pub const STD_VIDEO_H264_CPB_CNT_LIST_SIZE: u32 = 32;
pub const STD_VIDEO_H264_PROFILE_IDC_HIGH: StdVideoH264ProfileIdc = 100;
pub const STD_VIDEO_H264_SCALING_LIST_4X4_NUM_ELEMENTS: u32 = 16;
pub const STD_VIDEO_H264_SCALING_LIST_4X4_NUM_LISTS: u32 = 6;
pub const STD_VIDEO_H264_SCALING_LIST_8X8_NUM_ELEMENTS: u32 = 64;
pub const STD_VIDEO_H264_SCALING_LIST_8X8_NUM_LISTS: u32 = 6;
pub const STD_VIDEO_H265_CHROMA_QP_OFFSET_LIST_SIZE: u32 = 6;
pub const STD_VIDEO_H265_CHROMA_QP_OFFSET_TILE_COLS_LIST_SIZE: u32 = 19;
pub const STD_VIDEO_H265_CHROMA_QP_OFFSET_TILE_ROWS_LIST_SIZE: u32 = 21;
pub const STD_VIDEO_H265_CPB_CNT_LIST_SIZE: u32 = 32;
pub const STD_VIDEO_H265_MAX_DPB_SIZE: u32 = 16;
pub const STD_VIDEO_H265_MAX_LONG_TERM_REF_PICS_SPS: u32 = 32;
pub const STD_VIDEO_H265_PREDICTOR_PALETTE_COMPONENTS_LIST_SIZE: u32 = 3;
pub const STD_VIDEO_H265_PREDICTOR_PALETTE_COMP_ENTRIES_LIST_SIZE: u32 = 128;
pub const STD_VIDEO_H265_PROFILE_IDC_MAIN_10: StdVideoH265ProfileIdc = 2;
pub const STD_VIDEO_H265_SCALING_LIST_16X16_NUM_ELEMENTS: u32 = 64;
pub const STD_VIDEO_H265_SCALING_LIST_16X16_NUM_LISTS: u32 = 6;
pub const STD_VIDEO_H265_SCALING_LIST_32X32_NUM_ELEMENTS: u32 = 64;
pub const STD_VIDEO_H265_SCALING_LIST_32X32_NUM_LISTS: u32 = 2;
pub const STD_VIDEO_H265_SCALING_LIST_4X4_NUM_ELEMENTS: u32 = 16;
pub const STD_VIDEO_H265_SCALING_LIST_4X4_NUM_LISTS: u32 = 6;
pub const STD_VIDEO_H265_SCALING_LIST_8X8_NUM_ELEMENTS: u32 = 64;
pub const STD_VIDEO_H265_SCALING_LIST_8X8_NUM_LISTS: u32 = 6;
pub const STD_VIDEO_H265_SUBLAYERS_LIST_SIZE: u32 = 7;
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoDecodeH264PictureInfo { pub flags: StdVideoDecodeH264PictureInfoFlags, pub seq_parameter_set_id: u8, pub pic_parameter_set_id: u8, pub reserved1: u8, pub reserved2: u8, pub frame_num: u16, pub idr_pic_id: u16, pub PicOrderCnt: [i32; STD_VIDEO_DECODE_H264_FIELD_ORDER_COUNT_LIST_SIZE as usize] }
impl Default for StdVideoDecodeH264PictureInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoDecodeH264PictureInfo = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoDecodeH264PictureInfoFlags { pub bits: u32 }
impl StdVideoDecodeH264PictureInfoFlags { pub const field_pic_flag: u32 = 1 << 0; pub const is_intra: u32 = 1 << 1; pub const IdrPicFlag: u32 = 1 << 2; pub const bottom_field_flag: u32 = 1 << 3; pub const is_reference: u32 = 1 << 4; pub const complementary_field_pair: u32 = 1 << 5; }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoDecodeH264ReferenceInfo { pub flags: StdVideoDecodeH264ReferenceInfoFlags, pub FrameNum: u16, pub reserved: u16, pub PicOrderCnt: [i32; STD_VIDEO_DECODE_H264_FIELD_ORDER_COUNT_LIST_SIZE as usize] }
impl Default for StdVideoDecodeH264ReferenceInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoDecodeH264ReferenceInfo = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoDecodeH264ReferenceInfoFlags { pub bits: u32 }
impl StdVideoDecodeH264ReferenceInfoFlags { pub const top_field_flag: u32 = 1 << 0; pub const bottom_field_flag: u32 = 1 << 1; pub const used_for_long_term_reference: u32 = 1 << 2; pub const is_non_existing: u32 = 1 << 3; }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoDecodeH265PictureInfo { pub flags: StdVideoDecodeH265PictureInfoFlags, pub sps_video_parameter_set_id: u8, pub pps_seq_parameter_set_id: u8, pub pps_pic_parameter_set_id: u8, pub NumDeltaPocsOfRefRpsIdx: u8, pub PicOrderCntVal: i32, pub NumBitsForSTRefPicSetInSlice: u16, pub reserved: u16, pub RefPicSetStCurrBefore: [u8; STD_VIDEO_DECODE_H265_REF_PIC_SET_LIST_SIZE as usize], pub RefPicSetStCurrAfter: [u8; STD_VIDEO_DECODE_H265_REF_PIC_SET_LIST_SIZE as usize], pub RefPicSetLtCurr: [u8; STD_VIDEO_DECODE_H265_REF_PIC_SET_LIST_SIZE as usize] }
impl Default for StdVideoDecodeH265PictureInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoDecodeH265PictureInfo = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoDecodeH265PictureInfoFlags { pub bits: u32 }
impl StdVideoDecodeH265PictureInfoFlags { pub const IrapPicFlag: u32 = 1 << 0; pub const IdrPicFlag: u32 = 1 << 1; pub const IsReference: u32 = 1 << 2; pub const short_term_ref_pic_set_sps_flag: u32 = 1 << 3; }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoDecodeH265ReferenceInfo { pub flags: StdVideoDecodeH265ReferenceInfoFlags, pub PicOrderCntVal: i32 }
impl Default for StdVideoDecodeH265ReferenceInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoDecodeH265ReferenceInfo = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoDecodeH265ReferenceInfoFlags { pub bits: u32 }
impl StdVideoDecodeH265ReferenceInfoFlags { pub const used_for_long_term_reference: u32 = 1 << 0; pub const unused_for_reference: u32 = 1 << 1; }
pub type StdVideoH264AspectRatioIdc = i32;
pub type StdVideoH264ChromaFormatIdc = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH264HrdParameters { pub cpb_cnt_minus1: u8, pub bit_rate_scale: u8, pub cpb_size_scale: u8, pub reserved1: u8, pub bit_rate_value_minus1: [u32; STD_VIDEO_H264_CPB_CNT_LIST_SIZE as usize], pub cpb_size_value_minus1: [u32; STD_VIDEO_H264_CPB_CNT_LIST_SIZE as usize], pub cbr_flag: [u8; STD_VIDEO_H264_CPB_CNT_LIST_SIZE as usize], pub initial_cpb_removal_delay_length_minus1: u32, pub cpb_removal_delay_length_minus1: u32, pub dpb_output_delay_length_minus1: u32, pub time_offset_length: u32 }
impl Default for StdVideoH264HrdParameters { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH264HrdParameters = unsafe { std::mem::zeroed() }; s } }
pub type StdVideoH264LevelIdc = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH264PictureParameterSet { pub flags: StdVideoH264PpsFlags, pub seq_parameter_set_id: u8, pub pic_parameter_set_id: u8, pub num_ref_idx_l0_default_active_minus1: u8, pub num_ref_idx_l1_default_active_minus1: u8, pub weighted_bipred_idc: StdVideoH264WeightedBipredIdc, pub pic_init_qp_minus26: i8, pub pic_init_qs_minus26: i8, pub chroma_qp_index_offset: i8, pub second_chroma_qp_index_offset: i8, pub pScalingLists: *const StdVideoH264ScalingLists }
impl Default for StdVideoH264PictureParameterSet { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH264PictureParameterSet = unsafe { std::mem::zeroed() }; s } }
pub type StdVideoH264PocType = i32;
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH264PpsFlags { pub bits: u32 }
impl StdVideoH264PpsFlags { pub const transform_8x8_mode_flag: u32 = 1 << 0; pub const redundant_pic_cnt_present_flag: u32 = 1 << 1; pub const constrained_intra_pred_flag: u32 = 1 << 2; pub const deblocking_filter_control_present_flag: u32 = 1 << 3; pub const weighted_pred_flag: u32 = 1 << 4; pub const bottom_field_pic_order_in_frame_present_flag: u32 = 1 << 5; pub const entropy_coding_mode_flag: u32 = 1 << 6; pub const pic_scaling_matrix_present_flag: u32 = 1 << 7; }
pub type StdVideoH264ProfileIdc = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH264ScalingLists { pub scaling_list_present_mask: u16, pub use_default_scaling_matrix_mask: u16, pub ScalingList4x4: [[u8; STD_VIDEO_H264_SCALING_LIST_4X4_NUM_ELEMENTS as usize]; STD_VIDEO_H264_SCALING_LIST_4X4_NUM_LISTS as usize], pub ScalingList8x8: [[u8; STD_VIDEO_H264_SCALING_LIST_8X8_NUM_ELEMENTS as usize]; STD_VIDEO_H264_SCALING_LIST_8X8_NUM_LISTS as usize] }
impl Default for StdVideoH264ScalingLists { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH264ScalingLists = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH264SequenceParameterSet { pub flags: StdVideoH264SpsFlags, pub profile_idc: StdVideoH264ProfileIdc, pub level_idc: StdVideoH264LevelIdc, pub chroma_format_idc: StdVideoH264ChromaFormatIdc, pub seq_parameter_set_id: u8, pub bit_depth_luma_minus8: u8, pub bit_depth_chroma_minus8: u8, pub log2_max_frame_num_minus4: u8, pub pic_order_cnt_type: StdVideoH264PocType, pub offset_for_non_ref_pic: i32, pub offset_for_top_to_bottom_field: i32, pub log2_max_pic_order_cnt_lsb_minus4: u8, pub num_ref_frames_in_pic_order_cnt_cycle: u8, pub max_num_ref_frames: u8, pub reserved1: u8, pub pic_width_in_mbs_minus1: u32, pub pic_height_in_map_units_minus1: u32, pub frame_crop_left_offset: u32, pub frame_crop_right_offset: u32, pub frame_crop_top_offset: u32, pub frame_crop_bottom_offset: u32, pub reserved2: u32, pub pOffsetForRefFrame: *const i32, pub pScalingLists: *const StdVideoH264ScalingLists, pub pSequenceParameterSetVui: *const StdVideoH264SequenceParameterSetVui }
impl Default for StdVideoH264SequenceParameterSet { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH264SequenceParameterSet = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH264SequenceParameterSetVui { pub flags: StdVideoH264SpsVuiFlags, pub aspect_ratio_idc: StdVideoH264AspectRatioIdc, pub sar_width: u16, pub sar_height: u16, pub video_format: u8, pub colour_primaries: u8, pub transfer_characteristics: u8, pub matrix_coefficients: u8, pub num_units_in_tick: u32, pub time_scale: u32, pub max_num_reorder_frames: u8, pub max_dec_frame_buffering: u8, pub chroma_sample_loc_type_top_field: u8, pub chroma_sample_loc_type_bottom_field: u8, pub reserved1: u32, pub pHrdParameters: *const StdVideoH264HrdParameters }
impl Default for StdVideoH264SequenceParameterSetVui { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH264SequenceParameterSetVui = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH264SpsFlags { pub bits: u32 }
impl StdVideoH264SpsFlags { pub const constraint_set0_flag: u32 = 1 << 0; pub const constraint_set1_flag: u32 = 1 << 1; pub const constraint_set2_flag: u32 = 1 << 2; pub const constraint_set3_flag: u32 = 1 << 3; pub const constraint_set4_flag: u32 = 1 << 4; pub const constraint_set5_flag: u32 = 1 << 5; pub const direct_8x8_inference_flag: u32 = 1 << 6; pub const mb_adaptive_frame_field_flag: u32 = 1 << 7; pub const frame_mbs_only_flag: u32 = 1 << 8; pub const delta_pic_order_always_zero_flag: u32 = 1 << 9; pub const separate_colour_plane_flag: u32 = 1 << 10; pub const gaps_in_frame_num_value_allowed_flag: u32 = 1 << 11; pub const qpprime_y_zero_transform_bypass_flag: u32 = 1 << 12; pub const frame_cropping_flag: u32 = 1 << 13; pub const seq_scaling_matrix_present_flag: u32 = 1 << 14; pub const vui_parameters_present_flag: u32 = 1 << 15; }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH264SpsVuiFlags { pub bits: u32 }
impl StdVideoH264SpsVuiFlags { pub const aspect_ratio_info_present_flag: u32 = 1 << 0; pub const overscan_info_present_flag: u32 = 1 << 1; pub const overscan_appropriate_flag: u32 = 1 << 2; pub const video_signal_type_present_flag: u32 = 1 << 3; pub const video_full_range_flag: u32 = 1 << 4; pub const color_description_present_flag: u32 = 1 << 5; pub const chroma_loc_info_present_flag: u32 = 1 << 6; pub const timing_info_present_flag: u32 = 1 << 7; pub const fixed_frame_rate_flag: u32 = 1 << 8; pub const bitstream_restriction_flag: u32 = 1 << 9; pub const nal_hrd_parameters_present_flag: u32 = 1 << 10; pub const vcl_hrd_parameters_present_flag: u32 = 1 << 11; }
pub type StdVideoH264WeightedBipredIdc = i32;
pub type StdVideoH265AspectRatioIdc = i32;
pub type StdVideoH265ChromaFormatIdc = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265DecPicBufMgr { pub max_latency_increase_plus1: [u32; STD_VIDEO_H265_SUBLAYERS_LIST_SIZE as usize], pub max_dec_pic_buffering_minus1: [u8; STD_VIDEO_H265_SUBLAYERS_LIST_SIZE as usize], pub max_num_reorder_pics: [u8; STD_VIDEO_H265_SUBLAYERS_LIST_SIZE as usize] }
impl Default for StdVideoH265DecPicBufMgr { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265DecPicBufMgr = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH265HrdFlags { pub bits: u32 }
impl StdVideoH265HrdFlags { pub const nal_hrd_parameters_present_flag: u32 = 1 << 0; pub const vcl_hrd_parameters_present_flag: u32 = 1 << 1; pub const sub_pic_hrd_params_present_flag: u32 = 1 << 2; pub const sub_pic_cpb_params_in_pic_timing_sei_flag: u32 = 1 << 3; pub const fixed_pic_rate_general_flag: u32 = 1 << 4; pub const fixed_pic_rate_within_cvs_flag: u32 = 1 << 12; pub const low_delay_hrd_flag: u32 = 1 << 20; }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265HrdParameters { pub flags: StdVideoH265HrdFlags, pub tick_divisor_minus2: u8, pub du_cpb_removal_delay_increment_length_minus1: u8, pub dpb_output_delay_du_length_minus1: u8, pub bit_rate_scale: u8, pub cpb_size_scale: u8, pub cpb_size_du_scale: u8, pub initial_cpb_removal_delay_length_minus1: u8, pub au_cpb_removal_delay_length_minus1: u8, pub dpb_output_delay_length_minus1: u8, pub cpb_cnt_minus1: [u8; STD_VIDEO_H265_SUBLAYERS_LIST_SIZE as usize], pub elemental_duration_in_tc_minus1: [u16; STD_VIDEO_H265_SUBLAYERS_LIST_SIZE as usize], pub reserved: [u16; 3], pub pSubLayerHrdParametersNal: *const StdVideoH265SubLayerHrdParameters, pub pSubLayerHrdParametersVcl: *const StdVideoH265SubLayerHrdParameters }
impl Default for StdVideoH265HrdParameters { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265HrdParameters = unsafe { std::mem::zeroed() }; s } }
pub type StdVideoH265LevelIdc = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265LongTermRefPicsSps { pub used_by_curr_pic_lt_sps_flag: u32, pub lt_ref_pic_poc_lsb_sps: [u32; STD_VIDEO_H265_MAX_LONG_TERM_REF_PICS_SPS as usize] }
impl Default for StdVideoH265LongTermRefPicsSps { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265LongTermRefPicsSps = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265PictureParameterSet { pub flags: StdVideoH265PpsFlags, pub pps_pic_parameter_set_id: u8, pub pps_seq_parameter_set_id: u8, pub sps_video_parameter_set_id: u8, pub num_extra_slice_header_bits: u8, pub num_ref_idx_l0_default_active_minus1: u8, pub num_ref_idx_l1_default_active_minus1: u8, pub init_qp_minus26: i8, pub diff_cu_qp_delta_depth: u8, pub pps_cb_qp_offset: i8, pub pps_cr_qp_offset: i8, pub pps_beta_offset_div2: i8, pub pps_tc_offset_div2: i8, pub log2_parallel_merge_level_minus2: u8, pub log2_max_transform_skip_block_size_minus2: u8, pub diff_cu_chroma_qp_offset_depth: u8, pub chroma_qp_offset_list_len_minus1: u8, pub cb_qp_offset_list: [i8; STD_VIDEO_H265_CHROMA_QP_OFFSET_LIST_SIZE as usize], pub cr_qp_offset_list: [i8; STD_VIDEO_H265_CHROMA_QP_OFFSET_LIST_SIZE as usize], pub log2_sao_offset_scale_luma: u8, pub log2_sao_offset_scale_chroma: u8, pub pps_act_y_qp_offset_plus5: i8, pub pps_act_cb_qp_offset_plus5: i8, pub pps_act_cr_qp_offset_plus3: i8, pub pps_num_palette_predictor_initializers: u8, pub luma_bit_depth_entry_minus8: u8, pub chroma_bit_depth_entry_minus8: u8, pub num_tile_columns_minus1: u8, pub num_tile_rows_minus1: u8, pub reserved1: u8, pub reserved2: u8, pub column_width_minus1: [u16; STD_VIDEO_H265_CHROMA_QP_OFFSET_TILE_COLS_LIST_SIZE as usize], pub row_height_minus1: [u16; STD_VIDEO_H265_CHROMA_QP_OFFSET_TILE_ROWS_LIST_SIZE as usize], pub reserved3: u32, pub pScalingLists: *const StdVideoH265ScalingLists, pub pPredictorPaletteEntries: *const StdVideoH265PredictorPaletteEntries }
impl Default for StdVideoH265PictureParameterSet { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265PictureParameterSet = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH265PpsFlags { pub bits: u32 }
impl StdVideoH265PpsFlags { pub const dependent_slice_segments_enabled_flag: u32 = 1 << 0; pub const output_flag_present_flag: u32 = 1 << 1; pub const sign_data_hiding_enabled_flag: u32 = 1 << 2; pub const cabac_init_present_flag: u32 = 1 << 3; pub const constrained_intra_pred_flag: u32 = 1 << 4; pub const transform_skip_enabled_flag: u32 = 1 << 5; pub const cu_qp_delta_enabled_flag: u32 = 1 << 6; pub const pps_slice_chroma_qp_offsets_present_flag: u32 = 1 << 7; pub const weighted_pred_flag: u32 = 1 << 8; pub const weighted_bipred_flag: u32 = 1 << 9; pub const transquant_bypass_enabled_flag: u32 = 1 << 10; pub const tiles_enabled_flag: u32 = 1 << 11; pub const entropy_coding_sync_enabled_flag: u32 = 1 << 12; pub const uniform_spacing_flag: u32 = 1 << 13; pub const loop_filter_across_tiles_enabled_flag: u32 = 1 << 14; pub const pps_loop_filter_across_slices_enabled_flag: u32 = 1 << 15; pub const deblocking_filter_control_present_flag: u32 = 1 << 16; pub const deblocking_filter_override_enabled_flag: u32 = 1 << 17; pub const pps_deblocking_filter_disabled_flag: u32 = 1 << 18; pub const pps_scaling_list_data_present_flag: u32 = 1 << 19; pub const lists_modification_present_flag: u32 = 1 << 20; pub const slice_segment_header_extension_present_flag: u32 = 1 << 21; pub const pps_extension_present_flag: u32 = 1 << 22; pub const cross_component_prediction_enabled_flag: u32 = 1 << 23; pub const chroma_qp_offset_list_enabled_flag: u32 = 1 << 24; pub const pps_curr_pic_ref_enabled_flag: u32 = 1 << 25; pub const residual_adaptive_colour_transform_enabled_flag: u32 = 1 << 26; pub const pps_slice_act_qp_offsets_present_flag: u32 = 1 << 27; pub const pps_palette_predictor_initializers_present_flag: u32 = 1 << 28; pub const monochrome_palette_flag: u32 = 1 << 29; pub const pps_range_extension_flag: u32 = 1 << 30; }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265PredictorPaletteEntries { pub PredictorPaletteEntries: [[u16; STD_VIDEO_H265_PREDICTOR_PALETTE_COMP_ENTRIES_LIST_SIZE as usize]; STD_VIDEO_H265_PREDICTOR_PALETTE_COMPONENTS_LIST_SIZE as usize] }
impl Default for StdVideoH265PredictorPaletteEntries { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265PredictorPaletteEntries = unsafe { std::mem::zeroed() }; s } }
pub type StdVideoH265ProfileIdc = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265ProfileTierLevel { pub flags: StdVideoH265ProfileTierLevelFlags, pub general_profile_idc: StdVideoH265ProfileIdc, pub general_level_idc: StdVideoH265LevelIdc }
impl Default for StdVideoH265ProfileTierLevel { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265ProfileTierLevel = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH265ProfileTierLevelFlags { pub bits: u32 }
impl StdVideoH265ProfileTierLevelFlags { pub const general_tier_flag: u32 = 1 << 0; pub const general_progressive_source_flag: u32 = 1 << 1; pub const general_interlaced_source_flag: u32 = 1 << 2; pub const general_non_packed_constraint_flag: u32 = 1 << 3; pub const general_frame_only_constraint_flag: u32 = 1 << 4; }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265ScalingLists { pub ScalingList4x4: [[u8; STD_VIDEO_H265_SCALING_LIST_4X4_NUM_ELEMENTS as usize]; STD_VIDEO_H265_SCALING_LIST_4X4_NUM_LISTS as usize], pub ScalingList8x8: [[u8; STD_VIDEO_H265_SCALING_LIST_8X8_NUM_ELEMENTS as usize]; STD_VIDEO_H265_SCALING_LIST_8X8_NUM_LISTS as usize], pub ScalingList16x16: [[u8; STD_VIDEO_H265_SCALING_LIST_16X16_NUM_ELEMENTS as usize]; STD_VIDEO_H265_SCALING_LIST_16X16_NUM_LISTS as usize], pub ScalingList32x32: [[u8; STD_VIDEO_H265_SCALING_LIST_32X32_NUM_ELEMENTS as usize]; STD_VIDEO_H265_SCALING_LIST_32X32_NUM_LISTS as usize], pub ScalingListDCCoef16x16: [u8; STD_VIDEO_H265_SCALING_LIST_16X16_NUM_LISTS as usize], pub ScalingListDCCoef32x32: [u8; STD_VIDEO_H265_SCALING_LIST_32X32_NUM_LISTS as usize] }
impl Default for StdVideoH265ScalingLists { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265ScalingLists = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265SequenceParameterSet { pub flags: StdVideoH265SpsFlags, pub chroma_format_idc: StdVideoH265ChromaFormatIdc, pub pic_width_in_luma_samples: u32, pub pic_height_in_luma_samples: u32, pub sps_video_parameter_set_id: u8, pub sps_max_sub_layers_minus1: u8, pub sps_seq_parameter_set_id: u8, pub bit_depth_luma_minus8: u8, pub bit_depth_chroma_minus8: u8, pub log2_max_pic_order_cnt_lsb_minus4: u8, pub log2_min_luma_coding_block_size_minus3: u8, pub log2_diff_max_min_luma_coding_block_size: u8, pub log2_min_luma_transform_block_size_minus2: u8, pub log2_diff_max_min_luma_transform_block_size: u8, pub max_transform_hierarchy_depth_inter: u8, pub max_transform_hierarchy_depth_intra: u8, pub num_short_term_ref_pic_sets: u8, pub num_long_term_ref_pics_sps: u8, pub pcm_sample_bit_depth_luma_minus1: u8, pub pcm_sample_bit_depth_chroma_minus1: u8, pub log2_min_pcm_luma_coding_block_size_minus3: u8, pub log2_diff_max_min_pcm_luma_coding_block_size: u8, pub reserved1: u8, pub reserved2: u8, pub palette_max_size: u8, pub delta_palette_max_predictor_size: u8, pub motion_vector_resolution_control_idc: u8, pub sps_num_palette_predictor_initializers_minus1: u8, pub conf_win_left_offset: u32, pub conf_win_right_offset: u32, pub conf_win_top_offset: u32, pub conf_win_bottom_offset: u32, pub pProfileTierLevel: *const StdVideoH265ProfileTierLevel, pub pDecPicBufMgr: *const StdVideoH265DecPicBufMgr, pub pScalingLists: *const StdVideoH265ScalingLists, pub pShortTermRefPicSet: *const StdVideoH265ShortTermRefPicSet, pub pLongTermRefPicsSps: *const StdVideoH265LongTermRefPicsSps, pub pSequenceParameterSetVui: *const StdVideoH265SequenceParameterSetVui, pub pPredictorPaletteEntries: *const StdVideoH265PredictorPaletteEntries }
impl Default for StdVideoH265SequenceParameterSet { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265SequenceParameterSet = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265SequenceParameterSetVui { pub flags: StdVideoH265SpsVuiFlags, pub aspect_ratio_idc: StdVideoH265AspectRatioIdc, pub sar_width: u16, pub sar_height: u16, pub video_format: u8, pub colour_primaries: u8, pub transfer_characteristics: u8, pub matrix_coeffs: u8, pub chroma_sample_loc_type_top_field: u8, pub chroma_sample_loc_type_bottom_field: u8, pub reserved1: u8, pub reserved2: u8, pub def_disp_win_left_offset: u16, pub def_disp_win_right_offset: u16, pub def_disp_win_top_offset: u16, pub def_disp_win_bottom_offset: u16, pub vui_num_units_in_tick: u32, pub vui_time_scale: u32, pub vui_num_ticks_poc_diff_one_minus1: u32, pub min_spatial_segmentation_idc: u16, pub reserved3: u16, pub max_bytes_per_pic_denom: u8, pub max_bits_per_min_cu_denom: u8, pub log2_max_mv_length_horizontal: u8, pub log2_max_mv_length_vertical: u8, pub pHrdParameters: *const StdVideoH265HrdParameters }
impl Default for StdVideoH265SequenceParameterSetVui { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265SequenceParameterSetVui = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265ShortTermRefPicSet { pub flags: StdVideoH265ShortTermRefPicSetFlags, pub delta_idx_minus1: u32, pub use_delta_flag: u16, pub abs_delta_rps_minus1: u16, pub used_by_curr_pic_flag: u16, pub used_by_curr_pic_s0_flag: u16, pub used_by_curr_pic_s1_flag: u16, pub reserved1: u16, pub reserved2: u8, pub reserved3: u8, pub num_negative_pics: u8, pub num_positive_pics: u8, pub delta_poc_s0_minus1: [u16; STD_VIDEO_H265_MAX_DPB_SIZE as usize], pub delta_poc_s1_minus1: [u16; STD_VIDEO_H265_MAX_DPB_SIZE as usize] }
impl Default for StdVideoH265ShortTermRefPicSet { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265ShortTermRefPicSet = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH265ShortTermRefPicSetFlags { pub bits: u32 }
impl StdVideoH265ShortTermRefPicSetFlags { pub const inter_ref_pic_set_prediction_flag: u32 = 1 << 0; pub const delta_rps_sign: u32 = 1 << 1; }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH265SpsFlags { pub bits: u32 }
impl StdVideoH265SpsFlags { pub const sps_temporal_id_nesting_flag: u32 = 1 << 0; pub const separate_colour_plane_flag: u32 = 1 << 1; pub const conformance_window_flag: u32 = 1 << 2; pub const sps_sub_layer_ordering_info_present_flag: u32 = 1 << 3; pub const scaling_list_enabled_flag: u32 = 1 << 4; pub const sps_scaling_list_data_present_flag: u32 = 1 << 5; pub const amp_enabled_flag: u32 = 1 << 6; pub const sample_adaptive_offset_enabled_flag: u32 = 1 << 7; pub const pcm_enabled_flag: u32 = 1 << 8; pub const pcm_loop_filter_disabled_flag: u32 = 1 << 9; pub const long_term_ref_pics_present_flag: u32 = 1 << 10; pub const sps_temporal_mvp_enabled_flag: u32 = 1 << 11; pub const strong_intra_smoothing_enabled_flag: u32 = 1 << 12; pub const vui_parameters_present_flag: u32 = 1 << 13; pub const sps_extension_present_flag: u32 = 1 << 14; pub const sps_range_extension_flag: u32 = 1 << 15; pub const transform_skip_rotation_enabled_flag: u32 = 1 << 16; pub const transform_skip_context_enabled_flag: u32 = 1 << 17; pub const implicit_rdpcm_enabled_flag: u32 = 1 << 18; pub const explicit_rdpcm_enabled_flag: u32 = 1 << 19; pub const extended_precision_processing_flag: u32 = 1 << 20; pub const intra_smoothing_disabled_flag: u32 = 1 << 21; pub const high_precision_offsets_enabled_flag: u32 = 1 << 22; pub const persistent_rice_adaptation_enabled_flag: u32 = 1 << 23; pub const cabac_bypass_alignment_enabled_flag: u32 = 1 << 24; pub const sps_scc_extension_flag: u32 = 1 << 25; pub const sps_curr_pic_ref_enabled_flag: u32 = 1 << 26; pub const palette_mode_enabled_flag: u32 = 1 << 27; pub const sps_palette_predictor_initializers_present_flag: u32 = 1 << 28; pub const intra_boundary_filtering_disabled_flag: u32 = 1 << 29; }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH265SpsVuiFlags { pub bits: u32 }
impl StdVideoH265SpsVuiFlags { pub const aspect_ratio_info_present_flag: u32 = 1 << 0; pub const overscan_info_present_flag: u32 = 1 << 1; pub const overscan_appropriate_flag: u32 = 1 << 2; pub const video_signal_type_present_flag: u32 = 1 << 3; pub const video_full_range_flag: u32 = 1 << 4; pub const colour_description_present_flag: u32 = 1 << 5; pub const chroma_loc_info_present_flag: u32 = 1 << 6; pub const neutral_chroma_indication_flag: u32 = 1 << 7; pub const field_seq_flag: u32 = 1 << 8; pub const frame_field_info_present_flag: u32 = 1 << 9; pub const default_display_window_flag: u32 = 1 << 10; pub const vui_timing_info_present_flag: u32 = 1 << 11; pub const vui_poc_proportional_to_timing_flag: u32 = 1 << 12; pub const vui_hrd_parameters_present_flag: u32 = 1 << 13; pub const bitstream_restriction_flag: u32 = 1 << 14; pub const tiles_fixed_structure_flag: u32 = 1 << 15; pub const motion_vectors_over_pic_boundaries_flag: u32 = 1 << 16; pub const restricted_ref_pic_lists_flag: u32 = 1 << 17; }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265SubLayerHrdParameters { pub bit_rate_value_minus1: [u32; STD_VIDEO_H265_CPB_CNT_LIST_SIZE as usize], pub cpb_size_value_minus1: [u32; STD_VIDEO_H265_CPB_CNT_LIST_SIZE as usize], pub cpb_size_du_value_minus1: [u32; STD_VIDEO_H265_CPB_CNT_LIST_SIZE as usize], pub bit_rate_du_value_minus1: [u32; STD_VIDEO_H265_CPB_CNT_LIST_SIZE as usize], pub cbr_flag: u32 }
impl Default for StdVideoH265SubLayerHrdParameters { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265SubLayerHrdParameters = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct StdVideoH265VideoParameterSet { pub flags: StdVideoH265VpsFlags, pub vps_video_parameter_set_id: u8, pub vps_max_sub_layers_minus1: u8, pub reserved1: u8, pub reserved2: u8, pub vps_num_units_in_tick: u32, pub vps_time_scale: u32, pub vps_num_ticks_poc_diff_one_minus1: u32, pub reserved3: u32, pub pDecPicBufMgr: *const StdVideoH265DecPicBufMgr, pub pHrdParameters: *const StdVideoH265HrdParameters, pub pProfileTierLevel: *const StdVideoH265ProfileTierLevel }
impl Default for StdVideoH265VideoParameterSet { fn default() -> Self { #[allow(unused_mut)] let mut s: StdVideoH265VideoParameterSet = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct StdVideoH265VpsFlags { pub bits: u32 }
impl StdVideoH265VpsFlags { pub const vps_temporal_id_nesting_flag: u32 = 1 << 0; pub const vps_sub_layer_ordering_info_present_flag: u32 = 1 << 1; pub const vps_timing_info_present_flag: u32 = 1 << 2; pub const vps_poc_proportional_to_timing_flag: u32 = 1 << 3; }
pub const VK_ACCESS_2_COLOR_ATTACHMENT_READ_BIT: VkAccessFlagBits2 = 0x00000080;
pub const VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT: VkAccessFlagBits2 = 0x00000100;
pub const VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_READ_BIT: VkAccessFlagBits2 = 0x00000200;
pub const VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT: VkAccessFlagBits2 = 0x00000400;
pub const VK_ACCESS_2_MEMORY_READ_BIT: VkAccessFlagBits2 = 0x00008000;
pub const VK_ACCESS_2_MEMORY_WRITE_BIT: VkAccessFlagBits2 = 0x00010000;
pub const VK_ACCESS_2_SHADER_READ_BIT: VkAccessFlagBits2 = 0x00000020;
pub const VK_ACCESS_2_TRANSFER_READ_BIT: VkAccessFlagBits2 = 0x00000800;
pub const VK_ACCESS_2_TRANSFER_WRITE_BIT: VkAccessFlagBits2 = 0x00001000;
pub const VK_ATTACHMENT_LOAD_OP_CLEAR: VkAttachmentLoadOp = 1;
pub const VK_ATTACHMENT_LOAD_OP_LOAD: VkAttachmentLoadOp = 0;
pub const VK_ATTACHMENT_STORE_OP_STORE: VkAttachmentStoreOp = 0;
pub const VK_BLEND_FACTOR_DST_ALPHA: VkBlendFactor = 8;
pub const VK_BLEND_FACTOR_DST_COLOR: VkBlendFactor = 4;
pub const VK_BLEND_FACTOR_ONE: VkBlendFactor = 1;
pub const VK_BLEND_FACTOR_ONE_MINUS_DST_ALPHA: VkBlendFactor = 9;
pub const VK_BLEND_FACTOR_ONE_MINUS_SRC1_COLOR: VkBlendFactor = 16;
pub const VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA: VkBlendFactor = 7;
pub const VK_BLEND_FACTOR_SRC1_COLOR: VkBlendFactor = 15;
pub const VK_BLEND_FACTOR_ZERO: VkBlendFactor = 0;
pub const VK_BLEND_OP_ADD: VkBlendOp = 0;
pub const VK_BLEND_OP_REVERSE_SUBTRACT: VkBlendOp = 2;
pub const VK_BLEND_OP_SUBTRACT: VkBlendOp = 1;
pub const VK_BUFFER_USAGE_INDEX_BUFFER_BIT: VkBufferUsageFlagBits = 0x00000040;
pub const VK_BUFFER_USAGE_STORAGE_BUFFER_BIT: VkBufferUsageFlagBits = 0x00000020;
pub const VK_BUFFER_USAGE_TRANSFER_DST_BIT: VkBufferUsageFlagBits = 0x00000002;
pub const VK_BUFFER_USAGE_TRANSFER_SRC_BIT: VkBufferUsageFlagBits = 0x00000001;
pub const VK_BUFFER_USAGE_VERTEX_BUFFER_BIT: VkBufferUsageFlagBits = 0x00000080;
pub const VK_BUFFER_USAGE_VIDEO_DECODE_SRC_BIT_KHR: VkBufferUsageFlagBits = 0x00002000;
pub const VK_COLOR_SPACE_EXTENDED_SRGB_LINEAR_EXT: VkColorSpaceKHR = 1000104002;
pub const VK_COLOR_SPACE_HDR10_ST2084_EXT: VkColorSpaceKHR = 1000104008;
pub const VK_COLOR_SPACE_SRGB_NONLINEAR_KHR: VkColorSpaceKHR = 0;
pub const VK_COMMAND_BUFFER_LEVEL_PRIMARY: VkCommandBufferLevel = 0;
pub const VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT: VkCommandBufferUsageFlagBits = 0x00000001;
pub const VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT: VkCommandPoolCreateFlagBits = 0x00000002;
pub const VK_COMMAND_POOL_CREATE_TRANSIENT_BIT: VkCommandPoolCreateFlagBits = 0x00000001;
pub const VK_COMPARE_OP_ALWAYS: VkCompareOp = 7;
pub const VK_COMPARE_OP_GREATER: VkCompareOp = 4;
pub const VK_COMPARE_OP_GREATER_OR_EQUAL: VkCompareOp = 6;
pub const VK_COMPARE_OP_LESS: VkCompareOp = 1;
pub const VK_COMPARE_OP_LESS_OR_EQUAL: VkCompareOp = 3;
pub const VK_COMPARE_OP_NEVER: VkCompareOp = 0;
pub const VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR: VkCompositeAlphaFlagBitsKHR = 0x00000001;
pub const VK_CULL_MODE_NONE: VkCullModeFlagBits = 0;
pub const VK_DESCRIPTOR_SET_LAYOUT_CREATE_PUSH_DESCRIPTOR_BIT_KHR: VkDescriptorSetLayoutCreateFlagBits = 0x00000001;
pub const VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER: VkDescriptorType = 1;
pub const VK_DESCRIPTOR_TYPE_STORAGE_BUFFER: VkDescriptorType = 7;
pub const VK_DYNAMIC_STATE_DEPTH_COMPARE_OP: VkDynamicState = 1000267008;
pub const VK_DYNAMIC_STATE_DEPTH_WRITE_ENABLE: VkDynamicState = 1000267007;
pub const VK_DYNAMIC_STATE_SCISSOR: VkDynamicState = 1;
pub const VK_DYNAMIC_STATE_VIEWPORT: VkDynamicState = 0;
pub const VK_ERROR_FORMAT_NOT_SUPPORTED: VkResult = -11;
pub const VK_ERROR_INCOMPATIBLE_DRIVER: VkResult = -9;
pub const VK_ERROR_INITIALIZATION_FAILED: VkResult = -3;
pub const VK_ERROR_LAYER_NOT_PRESENT: VkResult = -6;
pub const VK_ERROR_MEMORY_MAP_FAILED: VkResult = -5;
pub const VK_ERROR_OUT_OF_DATE_KHR: VkResult = -1000001004;
pub const VK_ERROR_OUT_OF_DEVICE_MEMORY: VkResult = -2;
pub const VK_EXT_HDR_METADATA_EXTENSION_NAME: &std::ffi::CStr = c"VK_EXT_hdr_metadata";
pub const VK_EXT_SURFACE_MAINTENANCE_1_EXTENSION_NAME: &std::ffi::CStr = c"VK_EXT_surface_maintenance1";
pub const VK_EXT_SWAPCHAIN_COLOR_SPACE_EXTENSION_NAME: &std::ffi::CStr = c"VK_EXT_swapchain_colorspace";
pub const VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME: &std::ffi::CStr = c"VK_EXT_swapchain_maintenance1";
pub const VK_FILTER_LINEAR: VkFilter = 1;
pub const VK_FILTER_NEAREST: VkFilter = 0;
pub const VK_FORMAT_A2B10G10R10_UNORM_PACK32: VkFormat = 64;
pub const VK_FORMAT_A2R10G10B10_UNORM_PACK32: VkFormat = 58;
pub const VK_FORMAT_B8G8R8A8_UNORM: VkFormat = 44;
pub const VK_FORMAT_BC7_UNORM_BLOCK: VkFormat = 145;
pub const VK_FORMAT_D32_SFLOAT: VkFormat = 126;
pub const VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BLEND_BIT: VkFormatFeatureFlagBits = 0x00000100;
pub const VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT: VkFormatFeatureFlagBits = 0x00001000;
pub const VK_FORMAT_FEATURE_TRANSFER_DST_BIT: VkFormatFeatureFlagBits = 0x00008000;
pub const VK_FORMAT_G10X6_B10X6R10X6_2PLANE_420_UNORM_3PACK16: VkFormat = 1000156013;
pub const VK_FORMAT_G8_B8R8_2PLANE_420_UNORM: VkFormat = 1000156003;
pub const VK_FORMAT_R16G16B16A16_SFLOAT: VkFormat = 97;
pub const VK_FORMAT_R16G16B16A16_UNORM: VkFormat = 91;
pub const VK_FORMAT_R16G16_SFLOAT: VkFormat = 83;
pub const VK_FORMAT_R16G16_UNORM: VkFormat = 77;
pub const VK_FORMAT_R16_UNORM: VkFormat = 70;
pub const VK_FORMAT_R32G32B32A32_SFLOAT: VkFormat = 109;
pub const VK_FORMAT_R32G32B32_SFLOAT: VkFormat = 106;
pub const VK_FORMAT_R32G32_SFLOAT: VkFormat = 103;
pub const VK_FORMAT_R32_SFLOAT: VkFormat = 100;
pub const VK_FORMAT_R8G8B8A8_UNORM: VkFormat = 37;
pub const VK_FORMAT_R8G8_UNORM: VkFormat = 16;
pub const VK_FORMAT_R8_UNORM: VkFormat = 9;
pub const VK_FORMAT_UNDEFINED: VkFormat = 0;
pub const VK_FRONT_FACE_CLOCKWISE: VkFrontFace = 1;
pub const VK_IMAGE_ASPECT_COLOR_BIT: VkImageAspectFlagBits = 0x00000001;
pub const VK_IMAGE_ASPECT_DEPTH_BIT: VkImageAspectFlagBits = 0x00000002;
pub const VK_IMAGE_ASPECT_PLANE_0_BIT: VkImageAspectFlagBits = 0x00000010;
pub const VK_IMAGE_ASPECT_PLANE_1_BIT: VkImageAspectFlagBits = 0x00000020;
pub const VK_IMAGE_LAYOUT_GENERAL: VkImageLayout = 1;
pub const VK_IMAGE_LAYOUT_PRESENT_SRC_KHR: VkImageLayout = 1000001002;
pub const VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL: VkImageLayout = 5;
pub const VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL: VkImageLayout = 6;
pub const VK_IMAGE_LAYOUT_UNDEFINED: VkImageLayout = 0;
pub const VK_IMAGE_LAYOUT_VIDEO_DECODE_DPB_KHR: VkImageLayout = 1000024002;
pub const VK_IMAGE_LAYOUT_VIDEO_DECODE_DST_KHR: VkImageLayout = 1000024000;
pub const VK_IMAGE_TILING_OPTIMAL: VkImageTiling = 0;
pub const VK_IMAGE_TYPE_2D: VkImageType = 1;
pub const VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT: VkImageUsageFlagBits = 0x00000010;
pub const VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT: VkImageUsageFlagBits = 0x00000020;
pub const VK_IMAGE_USAGE_SAMPLED_BIT: VkImageUsageFlagBits = 0x00000004;
pub const VK_IMAGE_USAGE_STORAGE_BIT: VkImageUsageFlagBits = 0x00000008;
pub const VK_IMAGE_USAGE_TRANSFER_DST_BIT: VkImageUsageFlagBits = 0x00000002;
pub const VK_IMAGE_USAGE_TRANSFER_SRC_BIT: VkImageUsageFlagBits = 0x00000001;
pub const VK_IMAGE_USAGE_VIDEO_DECODE_DPB_BIT_KHR: VkImageUsageFlagBits = 0x00001000;
pub const VK_IMAGE_USAGE_VIDEO_DECODE_DST_BIT_KHR: VkImageUsageFlagBits = 0x00000400;
pub const VK_IMAGE_VIEW_TYPE_2D: VkImageViewType = 1;
pub const VK_IMAGE_VIEW_TYPE_2D_ARRAY: VkImageViewType = 5;
pub const VK_INCOMPLETE: VkResult = 5;
pub const VK_INDEX_TYPE_UINT32: VkIndexType = 1;
pub const VK_KHR_GET_SURFACE_CAPABILITIES_2_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_get_surface_capabilities2";
pub const VK_KHR_PUSH_DESCRIPTOR_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_push_descriptor";
pub const VK_KHR_SURFACE_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_surface";
pub const VK_KHR_SWAPCHAIN_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_swapchain";
pub const VK_KHR_VIDEO_DECODE_H264_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_video_decode_h264";
pub const VK_KHR_VIDEO_DECODE_H265_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_video_decode_h265";
pub const VK_KHR_VIDEO_DECODE_QUEUE_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_video_decode_queue";
pub const VK_KHR_VIDEO_QUEUE_EXTENSION_NAME: &std::ffi::CStr = c"VK_KHR_video_queue";
pub const VK_LOGIC_OP_COPY: VkLogicOp = 3;
pub const VK_MAX_EXTENSION_NAME_SIZE: u32 = 256;
pub const VK_MAX_MEMORY_HEAPS: u32 = 16;
pub const VK_MAX_MEMORY_TYPES: u32 = 32;
pub const VK_MAX_PHYSICAL_DEVICE_NAME_SIZE: u32 = 256;
pub const VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT: VkMemoryPropertyFlagBits = 0x00000001;
pub const VK_MEMORY_PROPERTY_HOST_CACHED_BIT: VkMemoryPropertyFlagBits = 0x00000008;
pub const VK_MEMORY_PROPERTY_HOST_COHERENT_BIT: VkMemoryPropertyFlagBits = 0x00000004;
pub const VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT: VkMemoryPropertyFlagBits = 0x00000002;
pub const VK_NOT_READY: VkResult = 1;
pub const VK_NVX_binary_import: u32 = 1;
pub const VK_NVX_image_view_handle: u32 = 1;
pub const VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU: VkPhysicalDeviceType = 2;
pub const VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU: VkPhysicalDeviceType = 1;
pub const VK_PIPELINE_BIND_POINT_COMPUTE: VkPipelineBindPoint = 1;
pub const VK_PIPELINE_BIND_POINT_GRAPHICS: VkPipelineBindPoint = 0;
pub const VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT: VkPipelineStageFlagBits2 = 0x00010000;
pub const VK_PIPELINE_STAGE_2_ALL_TRANSFER_BIT: VkPipelineStageFlagBits2 = 0x00001000;
pub const VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT: VkPipelineStageFlagBits2 = 0x00000400;
pub const VK_PIPELINE_STAGE_2_EARLY_FRAGMENT_TESTS_BIT: VkPipelineStageFlagBits2 = 0x00000100;
pub const VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT: VkPipelineStageFlagBits2 = 0x00000080;
pub const VK_PIPELINE_STAGE_2_LATE_FRAGMENT_TESTS_BIT: VkPipelineStageFlagBits2 = 0x00000200;
pub const VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT: VkPipelineStageFlagBits = 0x00002000;
pub const VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT: VkPipelineStageFlagBits = 0x00000001;
pub const VK_POLYGON_MODE_FILL: VkPolygonMode = 0;
pub const VK_PRESENT_MODE_FIFO_KHR: VkPresentModeKHR = 2;
pub const VK_PRESENT_MODE_FIFO_RELAXED_KHR: VkPresentModeKHR = 3;
pub const VK_PRESENT_MODE_IMMEDIATE_KHR: VkPresentModeKHR = 0;
pub const VK_PRESENT_MODE_MAILBOX_KHR: VkPresentModeKHR = 1;
pub const VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST: VkPrimitiveTopology = 3;
pub const VK_QUERY_RESULT_64_BIT: VkQueryResultFlagBits = 0x00000001;
pub const VK_QUERY_TYPE_TIMESTAMP: VkQueryType = 2;
pub const VK_QUEUE_FAMILY_IGNORED: u32 = !0;
pub const VK_QUEUE_TRANSFER_BIT: VkQueueFlagBits = 0x00000004;
pub const VK_QUEUE_VIDEO_DECODE_BIT_KHR: VkQueueFlagBits = 0x00000020;
pub const VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE: VkSamplerAddressMode = 2;
pub const VK_SAMPLER_ADDRESS_MODE_REPEAT: VkSamplerAddressMode = 0;
pub const VK_SAMPLER_MIPMAP_MODE_LINEAR: VkSamplerMipmapMode = 1;
pub const VK_SAMPLER_MIPMAP_MODE_NEAREST: VkSamplerMipmapMode = 0;
pub const VK_SAMPLE_COUNT_1_BIT: VkSampleCountFlagBits = 0x00000001;
pub const VK_SEMAPHORE_TYPE_TIMELINE: VkSemaphoreType = 1;
pub const VK_SHADER_STAGE_COMPUTE_BIT: VkShaderStageFlagBits = 0x00000020;
pub const VK_SHADER_STAGE_FRAGMENT_BIT: VkShaderStageFlagBits = 0x00000010;
pub const VK_SHADER_STAGE_VERTEX_BIT: VkShaderStageFlagBits = 0x00000001;
pub const VK_SHARING_MODE_CONCURRENT: VkSharingMode = 1;
pub const VK_STRUCTURE_TYPE_APPLICATION_INFO: VkStructureType = 0;
pub const VK_STRUCTURE_TYPE_BIND_VIDEO_SESSION_MEMORY_INFO_KHR: VkStructureType = 1000023004;
pub const VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO: VkStructureType = 12;
pub const VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER_2: VkStructureType = 1000314001;
pub const VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO: VkStructureType = 40;
pub const VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO: VkStructureType = 42;
pub const VK_STRUCTURE_TYPE_COMMAND_BUFFER_INHERITANCE_INFO: VkStructureType = 41;
pub const VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO: VkStructureType = 1000314006;
pub const VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO: VkStructureType = 39;
pub const VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO: VkStructureType = 29;
pub const VK_STRUCTURE_TYPE_DEPENDENCY_INFO: VkStructureType = 1000314003;
pub const VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO: VkStructureType = 32;
pub const VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO: VkStructureType = 3;
pub const VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO: VkStructureType = 2;
pub const VK_STRUCTURE_TYPE_FENCE_CREATE_INFO: VkStructureType = 8;
pub const VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO: VkStructureType = 28;
pub const VK_STRUCTURE_TYPE_HDR_METADATA_EXT: VkStructureType = 1000105000;
pub const VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO: VkStructureType = 14;
pub const VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2: VkStructureType = 1000314002;
pub const VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO: VkStructureType = 15;
pub const VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO: VkStructureType = 1;
pub const VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO: VkStructureType = 5;
pub const VK_STRUCTURE_TYPE_MEMORY_BARRIER_2: VkStructureType = 1000314000;
pub const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2: VkStructureType = 1000059000;
pub const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SURFACE_INFO_2_KHR: VkStructureType = 1000119000;
pub const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT: VkStructureType = 1000275000;
pub const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VIDEO_FORMAT_INFO_KHR: VkStructureType = 1000023014;
pub const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES: VkStructureType = 51;
pub const VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES: VkStructureType = 53;
pub const VK_STRUCTURE_TYPE_PIPELINE_CACHE_CREATE_INFO: VkStructureType = 17;
pub const VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO: VkStructureType = 26;
pub const VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO: VkStructureType = 25;
pub const VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO: VkStructureType = 27;
pub const VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO: VkStructureType = 20;
pub const VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO: VkStructureType = 30;
pub const VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO: VkStructureType = 24;
pub const VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO: VkStructureType = 23;
pub const VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO: VkStructureType = 1000044002;
pub const VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO: VkStructureType = 18;
pub const VK_STRUCTURE_TYPE_PIPELINE_TESSELLATION_STATE_CREATE_INFO: VkStructureType = 21;
pub const VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO: VkStructureType = 19;
pub const VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO: VkStructureType = 22;
pub const VK_STRUCTURE_TYPE_PRESENT_INFO_KHR: VkStructureType = 1000001001;
pub const VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO: VkStructureType = 11;
pub const VK_STRUCTURE_TYPE_QUEUE_FAMILY_PROPERTIES_2: VkStructureType = 1000059005;
pub const VK_STRUCTURE_TYPE_QUEUE_FAMILY_VIDEO_PROPERTIES_KHR: VkStructureType = 1000023012;
pub const VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO: VkStructureType = 1000044001;
pub const VK_STRUCTURE_TYPE_RENDERING_INFO: VkStructureType = 1000044000;
pub const VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO: VkStructureType = 31;
pub const VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO: VkStructureType = 9;
pub const VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO: VkStructureType = 1000314005;
pub const VK_STRUCTURE_TYPE_SEMAPHORE_TYPE_CREATE_INFO: VkStructureType = 1000207002;
pub const VK_STRUCTURE_TYPE_SEMAPHORE_WAIT_INFO: VkStructureType = 1000207004;
pub const VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO: VkStructureType = 16;
pub const VK_STRUCTURE_TYPE_SUBMIT_INFO_2: VkStructureType = 1000314004;
pub const VK_STRUCTURE_TYPE_SURFACE_CAPABILITIES_2_KHR: VkStructureType = 1000119001;
pub const VK_STRUCTURE_TYPE_SURFACE_PRESENT_MODE_COMPATIBILITY_EXT: VkStructureType = 1000274002;
pub const VK_STRUCTURE_TYPE_SURFACE_PRESENT_MODE_EXT: VkStructureType = 1000274000;
pub const VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR: VkStructureType = 1000001000;
pub const VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_MODES_CREATE_INFO_EXT: VkStructureType = 1000275002;
pub const VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_MODE_INFO_EXT: VkStructureType = 1000275003;
pub const VK_STRUCTURE_TYPE_VIDEO_BEGIN_CODING_INFO_KHR: VkStructureType = 1000023008;
pub const VK_STRUCTURE_TYPE_VIDEO_CAPABILITIES_KHR: VkStructureType = 1000023001;
pub const VK_STRUCTURE_TYPE_VIDEO_CODING_CONTROL_INFO_KHR: VkStructureType = 1000023010;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_CAPABILITIES_KHR: VkStructureType = 1000024001;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_CAPABILITIES_KHR: VkStructureType = 1000040000;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_DPB_SLOT_INFO_KHR: VkStructureType = 1000040006;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_PICTURE_INFO_KHR: VkStructureType = 1000040001;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_PROFILE_INFO_KHR: VkStructureType = 1000040003;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_SESSION_PARAMETERS_ADD_INFO_KHR: VkStructureType = 1000040005;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_SESSION_PARAMETERS_CREATE_INFO_KHR: VkStructureType = 1000040004;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_CAPABILITIES_KHR: VkStructureType = 1000187000;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_DPB_SLOT_INFO_KHR: VkStructureType = 1000187005;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_PICTURE_INFO_KHR: VkStructureType = 1000187004;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_PROFILE_INFO_KHR: VkStructureType = 1000187003;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_SESSION_PARAMETERS_ADD_INFO_KHR: VkStructureType = 1000187002;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_SESSION_PARAMETERS_CREATE_INFO_KHR: VkStructureType = 1000187001;
pub const VK_STRUCTURE_TYPE_VIDEO_DECODE_INFO_KHR: VkStructureType = 1000024000;
pub const VK_STRUCTURE_TYPE_VIDEO_END_CODING_INFO_KHR: VkStructureType = 1000023009;
pub const VK_STRUCTURE_TYPE_VIDEO_FORMAT_PROPERTIES_KHR: VkStructureType = 1000023015;
pub const VK_STRUCTURE_TYPE_VIDEO_PICTURE_RESOURCE_INFO_KHR: VkStructureType = 1000023002;
pub const VK_STRUCTURE_TYPE_VIDEO_PROFILE_INFO_KHR: VkStructureType = 1000023000;
pub const VK_STRUCTURE_TYPE_VIDEO_PROFILE_LIST_INFO_KHR: VkStructureType = 1000023013;
pub const VK_STRUCTURE_TYPE_VIDEO_REFERENCE_SLOT_INFO_KHR: VkStructureType = 1000023011;
pub const VK_STRUCTURE_TYPE_VIDEO_SESSION_CREATE_INFO_KHR: VkStructureType = 1000023005;
pub const VK_STRUCTURE_TYPE_VIDEO_SESSION_MEMORY_REQUIREMENTS_KHR: VkStructureType = 1000023003;
pub const VK_STRUCTURE_TYPE_VIDEO_SESSION_PARAMETERS_CREATE_INFO_KHR: VkStructureType = 1000023006;
pub const VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET: VkStructureType = 35;
pub const VK_SUBOPTIMAL_KHR: VkResult = 1000001003;
pub const VK_SUCCESS: VkResult = 0;
pub const VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR: VkSurfaceTransformFlagBitsKHR = 0x00000001;
pub const VK_TIMEOUT: VkResult = 2;
pub const VK_UUID_SIZE: u32 = 16;
pub const VK_VERTEX_INPUT_RATE_VERTEX: VkVertexInputRate = 0;
pub const VK_VIDEO_CHROMA_SUBSAMPLING_420_BIT_KHR: VkVideoChromaSubsamplingFlagBitsKHR = 0x00000002;
pub const VK_VIDEO_CODEC_OPERATION_DECODE_H264_BIT_KHR: VkVideoCodecOperationFlagBitsKHR = 0x00000001;
pub const VK_VIDEO_CODEC_OPERATION_DECODE_H265_BIT_KHR: VkVideoCodecOperationFlagBitsKHR = 0x00000002;
pub const VK_VIDEO_CODING_CONTROL_RESET_BIT_KHR: VkVideoCodingControlFlagBitsKHR = 0x00000001;
pub const VK_VIDEO_COMPONENT_BIT_DEPTH_10_BIT_KHR: VkVideoComponentBitDepthFlagBitsKHR = 0x00000004;
pub const VK_VIDEO_COMPONENT_BIT_DEPTH_8_BIT_KHR: VkVideoComponentBitDepthFlagBitsKHR = 0x00000001;
pub const VK_VIDEO_DECODE_CAPABILITY_DPB_AND_OUTPUT_COINCIDE_BIT_KHR: VkVideoDecodeCapabilityFlagBitsKHR = 0x00000001;
pub const VK_VIDEO_DECODE_H264_PICTURE_LAYOUT_PROGRESSIVE_KHR: VkVideoDecodeH264PictureLayoutFlagBitsKHR = 0;
pub const VK_WHOLE_SIZE: u64 = !0;
pub type VkAccessFlagBits2 = VkFlags64;
pub type VkAccessFlags2 = VkFlags64;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkAllocationCallbacks { pub pUserData: *mut c_void, pub pfnAllocation: *const c_void, pub pfnReallocation: *const c_void, pub pfnFree: *const c_void, pub pfnInternalAllocation: *const c_void, pub pfnInternalFree: *const c_void }
impl Default for VkAllocationCallbacks { fn default() -> Self { #[allow(unused_mut)] let mut s: VkAllocationCallbacks = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkApplicationInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub pApplicationName: *const c_char, pub applicationVersion: u32, pub pEngineName: *const c_char, pub engineVersion: u32, pub apiVersion: u32 }
impl Default for VkApplicationInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkApplicationInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_APPLICATION_INFO; s } }
pub type VkAttachmentLoadOp = i32;
pub type VkAttachmentStoreOp = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkBindVideoSessionMemoryInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub memoryBindIndex: u32, pub memory: VkDeviceMemory, pub memoryOffset: VkDeviceSize, pub memorySize: VkDeviceSize }
impl Default for VkBindVideoSessionMemoryInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkBindVideoSessionMemoryInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_BIND_VIDEO_SESSION_MEMORY_INFO_KHR; s } }
pub type VkBlendFactor = i32;
pub type VkBlendOp = i32;
pub type VkBool32 = u32;
pub type VkBorderColor = i32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkBuffer(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkBufferCopy { pub srcOffset: VkDeviceSize, pub dstOffset: VkDeviceSize, pub size: VkDeviceSize }
impl Default for VkBufferCopy { fn default() -> Self { #[allow(unused_mut)] let mut s: VkBufferCopy = unsafe { std::mem::zeroed() }; s } }
pub type VkBufferCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkBufferCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkBufferCreateFlags, pub size: VkDeviceSize, pub usage: VkBufferUsageFlags, pub sharingMode: VkSharingMode, pub queueFamilyIndexCount: u32, pub pQueueFamilyIndices: *const u32 }
impl Default for VkBufferCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkBufferCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkBufferImageCopy { pub bufferOffset: VkDeviceSize, pub bufferRowLength: u32, pub bufferImageHeight: u32, pub imageSubresource: VkImageSubresourceLayers, pub imageOffset: VkOffset3D, pub imageExtent: VkExtent3D }
impl Default for VkBufferImageCopy { fn default() -> Self { #[allow(unused_mut)] let mut s: VkBufferImageCopy = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkBufferMemoryBarrier2 { pub sType: VkStructureType, pub pNext: *const c_void, pub srcStageMask: VkPipelineStageFlags2, pub srcAccessMask: VkAccessFlags2, pub dstStageMask: VkPipelineStageFlags2, pub dstAccessMask: VkAccessFlags2, pub srcQueueFamilyIndex: u32, pub dstQueueFamilyIndex: u32, pub buffer: VkBuffer, pub offset: VkDeviceSize, pub size: VkDeviceSize }
impl Default for VkBufferMemoryBarrier2 { fn default() -> Self { #[allow(unused_mut)] let mut s: VkBufferMemoryBarrier2 = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER_2; s } }
pub type VkBufferUsageFlagBits = u32;
pub type VkBufferUsageFlags = VkFlags;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkBufferView(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub union VkClearColorValue { pub float32: [f32; 4], pub int32: [i32; 4], pub uint32: [u32; 4] }
impl Default for VkClearColorValue { fn default() -> Self { unsafe { std::mem::zeroed() } } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkClearDepthStencilValue { pub depth: f32, pub stencil: u32 }
impl Default for VkClearDepthStencilValue { fn default() -> Self { #[allow(unused_mut)] let mut s: VkClearDepthStencilValue = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub union VkClearValue { pub color: VkClearColorValue, pub depthStencil: VkClearDepthStencilValue }
impl Default for VkClearValue { fn default() -> Self { unsafe { std::mem::zeroed() } } }
pub type VkColorComponentFlags = VkFlags;
pub type VkColorSpaceKHR = i32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkCommandBuffer(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkCommandBufferAllocateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub commandPool: VkCommandPool, pub level: VkCommandBufferLevel, pub commandBufferCount: u32 }
impl Default for VkCommandBufferAllocateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkCommandBufferAllocateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkCommandBufferBeginInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkCommandBufferUsageFlags, pub pInheritanceInfo: *const VkCommandBufferInheritanceInfo }
impl Default for VkCommandBufferBeginInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkCommandBufferBeginInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkCommandBufferInheritanceInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub renderPass: VkRenderPass, pub subpass: u32, pub framebuffer: VkFramebuffer, pub occlusionQueryEnable: VkBool32, pub queryFlags: VkQueryControlFlags, pub pipelineStatistics: VkQueryPipelineStatisticFlags }
impl Default for VkCommandBufferInheritanceInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkCommandBufferInheritanceInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_INHERITANCE_INFO; s } }
pub type VkCommandBufferLevel = i32;
pub type VkCommandBufferResetFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkCommandBufferSubmitInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub commandBuffer: VkCommandBuffer, pub deviceMask: u32 }
impl Default for VkCommandBufferSubmitInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkCommandBufferSubmitInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO; s } }
pub type VkCommandBufferUsageFlagBits = u32;
pub type VkCommandBufferUsageFlags = VkFlags;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkCommandPool(pub u64);
pub type VkCommandPoolCreateFlagBits = u32;
pub type VkCommandPoolCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkCommandPoolCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkCommandPoolCreateFlags, pub queueFamilyIndex: u32 }
impl Default for VkCommandPoolCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkCommandPoolCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO; s } }
pub type VkCommandPoolResetFlags = VkFlags;
pub type VkCompareOp = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkComponentMapping { pub r: VkComponentSwizzle, pub g: VkComponentSwizzle, pub b: VkComponentSwizzle, pub a: VkComponentSwizzle }
impl Default for VkComponentMapping { fn default() -> Self { #[allow(unused_mut)] let mut s: VkComponentMapping = unsafe { std::mem::zeroed() }; s } }
pub type VkComponentSwizzle = i32;
pub type VkCompositeAlphaFlagBitsKHR = u32;
pub type VkCompositeAlphaFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkComputePipelineCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineCreateFlags, pub stage: VkPipelineShaderStageCreateInfo, pub layout: VkPipelineLayout, pub basePipelineHandle: VkPipeline, pub basePipelineIndex: i32 }
impl Default for VkComputePipelineCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkComputePipelineCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO; s } }
pub type VkCullModeFlagBits = u32;
pub type VkCullModeFlags = VkFlags;
pub type VkDependencyFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkDependencyInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub dependencyFlags: VkDependencyFlags, pub memoryBarrierCount: u32, pub pMemoryBarriers: *const VkMemoryBarrier2, pub bufferMemoryBarrierCount: u32, pub pBufferMemoryBarriers: *const VkBufferMemoryBarrier2, pub imageMemoryBarrierCount: u32, pub pImageMemoryBarriers: *const VkImageMemoryBarrier2 }
impl Default for VkDependencyInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkDependencyInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_DEPENDENCY_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkDescriptorBufferInfo { pub buffer: VkBuffer, pub offset: VkDeviceSize, pub range: VkDeviceSize }
impl Default for VkDescriptorBufferInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkDescriptorBufferInfo = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkDescriptorImageInfo { pub sampler: VkSampler, pub imageView: VkImageView, pub imageLayout: VkImageLayout }
impl Default for VkDescriptorImageInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkDescriptorImageInfo = unsafe { std::mem::zeroed() }; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkDescriptorSet(pub u64);
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkDescriptorSetLayout(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkDescriptorSetLayoutBinding { pub binding: u32, pub descriptorType: VkDescriptorType, pub descriptorCount: u32, pub stageFlags: VkShaderStageFlags, pub pImmutableSamplers: *const VkSampler }
impl Default for VkDescriptorSetLayoutBinding { fn default() -> Self { #[allow(unused_mut)] let mut s: VkDescriptorSetLayoutBinding = unsafe { std::mem::zeroed() }; s } }
pub type VkDescriptorSetLayoutCreateFlagBits = u32;
pub type VkDescriptorSetLayoutCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkDescriptorSetLayoutCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkDescriptorSetLayoutCreateFlags, pub bindingCount: u32, pub pBindings: *const VkDescriptorSetLayoutBinding }
impl Default for VkDescriptorSetLayoutCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkDescriptorSetLayoutCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO; s } }
pub type VkDescriptorType = i32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkDevice(pub u64);
pub type VkDeviceCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkDeviceCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkDeviceCreateFlags, pub queueCreateInfoCount: u32, pub pQueueCreateInfos: *const VkDeviceQueueCreateInfo, pub enabledLayerCount: u32, pub ppEnabledLayerNames: *const *const c_char, pub enabledExtensionCount: u32, pub ppEnabledExtensionNames: *const *const c_char, pub pEnabledFeatures: *const VkPhysicalDeviceFeatures }
impl Default for VkDeviceCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkDeviceCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkDeviceMemory(pub u64);
pub type VkDeviceQueueCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkDeviceQueueCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkDeviceQueueCreateFlags, pub queueFamilyIndex: u32, pub queueCount: u32, pub pQueuePriorities: *const f32 }
impl Default for VkDeviceQueueCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkDeviceQueueCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO; s } }
pub type VkDeviceSize = u64;
pub type VkDynamicState = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkExtensionProperties { pub extensionName: [c_char; VK_MAX_EXTENSION_NAME_SIZE as usize], pub specVersion: u32 }
impl Default for VkExtensionProperties { fn default() -> Self { #[allow(unused_mut)] let mut s: VkExtensionProperties = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkExtent2D { pub width: u32, pub height: u32 }
impl Default for VkExtent2D { fn default() -> Self { #[allow(unused_mut)] let mut s: VkExtent2D = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkExtent3D { pub width: u32, pub height: u32, pub depth: u32 }
impl Default for VkExtent3D { fn default() -> Self { #[allow(unused_mut)] let mut s: VkExtent3D = unsafe { std::mem::zeroed() }; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkFence(pub u64);
pub type VkFenceCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkFenceCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkFenceCreateFlags }
impl Default for VkFenceCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkFenceCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_FENCE_CREATE_INFO; s } }
pub type VkFilter = i32;
pub type VkFlags = u32;
pub type VkFlags64 = u64;
pub type VkFormat = i32;
pub type VkFormatFeatureFlagBits = u32;
pub type VkFormatFeatureFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkFormatProperties { pub linearTilingFeatures: VkFormatFeatureFlags, pub optimalTilingFeatures: VkFormatFeatureFlags, pub bufferFeatures: VkFormatFeatureFlags }
impl Default for VkFormatProperties { fn default() -> Self { #[allow(unused_mut)] let mut s: VkFormatProperties = unsafe { std::mem::zeroed() }; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkFramebuffer(pub u64);
pub type VkFrontFace = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkGraphicsPipelineCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineCreateFlags, pub stageCount: u32, pub pStages: *const VkPipelineShaderStageCreateInfo, pub pVertexInputState: *const VkPipelineVertexInputStateCreateInfo, pub pInputAssemblyState: *const VkPipelineInputAssemblyStateCreateInfo, pub pTessellationState: *const VkPipelineTessellationStateCreateInfo, pub pViewportState: *const VkPipelineViewportStateCreateInfo, pub pRasterizationState: *const VkPipelineRasterizationStateCreateInfo, pub pMultisampleState: *const VkPipelineMultisampleStateCreateInfo, pub pDepthStencilState: *const VkPipelineDepthStencilStateCreateInfo, pub pColorBlendState: *const VkPipelineColorBlendStateCreateInfo, pub pDynamicState: *const VkPipelineDynamicStateCreateInfo, pub layout: VkPipelineLayout, pub renderPass: VkRenderPass, pub subpass: u32, pub basePipelineHandle: VkPipeline, pub basePipelineIndex: i32 }
impl Default for VkGraphicsPipelineCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkGraphicsPipelineCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkHdrMetadataEXT { pub sType: VkStructureType, pub pNext: *const c_void, pub displayPrimaryRed: VkXYColorEXT, pub displayPrimaryGreen: VkXYColorEXT, pub displayPrimaryBlue: VkXYColorEXT, pub whitePoint: VkXYColorEXT, pub maxLuminance: f32, pub minLuminance: f32, pub maxContentLightLevel: f32, pub maxFrameAverageLightLevel: f32 }
impl Default for VkHdrMetadataEXT { fn default() -> Self { #[allow(unused_mut)] let mut s: VkHdrMetadataEXT = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_HDR_METADATA_EXT; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkImage(pub u64);
pub type VkImageAspectFlagBits = u32;
pub type VkImageAspectFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageCopy { pub srcSubresource: VkImageSubresourceLayers, pub srcOffset: VkOffset3D, pub dstSubresource: VkImageSubresourceLayers, pub dstOffset: VkOffset3D, pub extent: VkExtent3D }
impl Default for VkImageCopy { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageCopy = unsafe { std::mem::zeroed() }; s } }
pub type VkImageCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkImageCreateFlags, pub imageType: VkImageType, pub format: VkFormat, pub extent: VkExtent3D, pub mipLevels: u32, pub arrayLayers: u32, pub samples: VkSampleCountFlagBits, pub tiling: VkImageTiling, pub usage: VkImageUsageFlags, pub sharingMode: VkSharingMode, pub queueFamilyIndexCount: u32, pub pQueueFamilyIndices: *const u32, pub initialLayout: VkImageLayout }
impl Default for VkImageCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageFormatProperties { pub maxExtent: VkExtent3D, pub maxMipLevels: u32, pub maxArrayLayers: u32, pub sampleCounts: VkSampleCountFlags, pub maxResourceSize: VkDeviceSize }
impl Default for VkImageFormatProperties { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageFormatProperties = unsafe { std::mem::zeroed() }; s } }
pub type VkImageLayout = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageMemoryBarrier2 { pub sType: VkStructureType, pub pNext: *const c_void, pub srcStageMask: VkPipelineStageFlags2, pub srcAccessMask: VkAccessFlags2, pub dstStageMask: VkPipelineStageFlags2, pub dstAccessMask: VkAccessFlags2, pub oldLayout: VkImageLayout, pub newLayout: VkImageLayout, pub srcQueueFamilyIndex: u32, pub dstQueueFamilyIndex: u32, pub image: VkImage, pub subresourceRange: VkImageSubresourceRange }
impl Default for VkImageMemoryBarrier2 { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageMemoryBarrier2 = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageResolve { pub srcSubresource: VkImageSubresourceLayers, pub srcOffset: VkOffset3D, pub dstSubresource: VkImageSubresourceLayers, pub dstOffset: VkOffset3D, pub extent: VkExtent3D }
impl Default for VkImageResolve { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageResolve = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageSubresourceLayers { pub aspectMask: VkImageAspectFlags, pub mipLevel: u32, pub baseArrayLayer: u32, pub layerCount: u32 }
impl Default for VkImageSubresourceLayers { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageSubresourceLayers = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageSubresourceRange { pub aspectMask: VkImageAspectFlags, pub baseMipLevel: u32, pub levelCount: u32, pub baseArrayLayer: u32, pub layerCount: u32 }
impl Default for VkImageSubresourceRange { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageSubresourceRange = unsafe { std::mem::zeroed() }; s } }
pub type VkImageTiling = i32;
pub type VkImageType = i32;
pub type VkImageUsageFlagBits = u32;
pub type VkImageUsageFlags = VkFlags;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkImageView(pub u64);
pub type VkImageViewCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkImageViewCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkImageViewCreateFlags, pub image: VkImage, pub viewType: VkImageViewType, pub format: VkFormat, pub components: VkComponentMapping, pub subresourceRange: VkImageSubresourceRange }
impl Default for VkImageViewCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkImageViewCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO; s } }
pub type VkImageViewType = i32;
pub type VkIndexType = i32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkInstance(pub u64);
pub type VkInstanceCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkInstanceCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkInstanceCreateFlags, pub pApplicationInfo: *const VkApplicationInfo, pub enabledLayerCount: u32, pub ppEnabledLayerNames: *const *const c_char, pub enabledExtensionCount: u32, pub ppEnabledExtensionNames: *const *const c_char }
impl Default for VkInstanceCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkInstanceCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO; s } }
pub type VkLogicOp = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkMemoryAllocateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub allocationSize: VkDeviceSize, pub memoryTypeIndex: u32 }
impl Default for VkMemoryAllocateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkMemoryAllocateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkMemoryBarrier2 { pub sType: VkStructureType, pub pNext: *const c_void, pub srcStageMask: VkPipelineStageFlags2, pub srcAccessMask: VkAccessFlags2, pub dstStageMask: VkPipelineStageFlags2, pub dstAccessMask: VkAccessFlags2 }
impl Default for VkMemoryBarrier2 { fn default() -> Self { #[allow(unused_mut)] let mut s: VkMemoryBarrier2 = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_MEMORY_BARRIER_2; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkMemoryHeap { pub size: VkDeviceSize, pub flags: VkMemoryHeapFlags }
impl Default for VkMemoryHeap { fn default() -> Self { #[allow(unused_mut)] let mut s: VkMemoryHeap = unsafe { std::mem::zeroed() }; s } }
pub type VkMemoryHeapFlags = VkFlags;
pub type VkMemoryMapFlags = VkFlags;
pub type VkMemoryPropertyFlagBits = u32;
pub type VkMemoryPropertyFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkMemoryRequirements { pub size: VkDeviceSize, pub alignment: VkDeviceSize, pub memoryTypeBits: u32 }
impl Default for VkMemoryRequirements { fn default() -> Self { #[allow(unused_mut)] let mut s: VkMemoryRequirements = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkMemoryType { pub propertyFlags: VkMemoryPropertyFlags, pub heapIndex: u32 }
impl Default for VkMemoryType { fn default() -> Self { #[allow(unused_mut)] let mut s: VkMemoryType = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkOffset2D { pub x: i32, pub y: i32 }
impl Default for VkOffset2D { fn default() -> Self { #[allow(unused_mut)] let mut s: VkOffset2D = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkOffset3D { pub x: i32, pub y: i32, pub z: i32 }
impl Default for VkOffset3D { fn default() -> Self { #[allow(unused_mut)] let mut s: VkOffset3D = unsafe { std::mem::zeroed() }; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkPhysicalDevice(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceFeatures { pub robustBufferAccess: VkBool32, pub fullDrawIndexUint32: VkBool32, pub imageCubeArray: VkBool32, pub independentBlend: VkBool32, pub geometryShader: VkBool32, pub tessellationShader: VkBool32, pub sampleRateShading: VkBool32, pub dualSrcBlend: VkBool32, pub logicOp: VkBool32, pub multiDrawIndirect: VkBool32, pub drawIndirectFirstInstance: VkBool32, pub depthClamp: VkBool32, pub depthBiasClamp: VkBool32, pub fillModeNonSolid: VkBool32, pub depthBounds: VkBool32, pub wideLines: VkBool32, pub largePoints: VkBool32, pub alphaToOne: VkBool32, pub multiViewport: VkBool32, pub samplerAnisotropy: VkBool32, pub textureCompressionETC2: VkBool32, pub textureCompressionASTC_LDR: VkBool32, pub textureCompressionBC: VkBool32, pub occlusionQueryPrecise: VkBool32, pub pipelineStatisticsQuery: VkBool32, pub vertexPipelineStoresAndAtomics: VkBool32, pub fragmentStoresAndAtomics: VkBool32, pub shaderTessellationAndGeometryPointSize: VkBool32, pub shaderImageGatherExtended: VkBool32, pub shaderStorageImageExtendedFormats: VkBool32, pub shaderStorageImageMultisample: VkBool32, pub shaderStorageImageReadWithoutFormat: VkBool32, pub shaderStorageImageWriteWithoutFormat: VkBool32, pub shaderUniformBufferArrayDynamicIndexing: VkBool32, pub shaderSampledImageArrayDynamicIndexing: VkBool32, pub shaderStorageBufferArrayDynamicIndexing: VkBool32, pub shaderStorageImageArrayDynamicIndexing: VkBool32, pub shaderClipDistance: VkBool32, pub shaderCullDistance: VkBool32, pub shaderFloat64: VkBool32, pub shaderInt64: VkBool32, pub shaderInt16: VkBool32, pub shaderResourceResidency: VkBool32, pub shaderResourceMinLod: VkBool32, pub sparseBinding: VkBool32, pub sparseResidencyBuffer: VkBool32, pub sparseResidencyImage2D: VkBool32, pub sparseResidencyImage3D: VkBool32, pub sparseResidency2Samples: VkBool32, pub sparseResidency4Samples: VkBool32, pub sparseResidency8Samples: VkBool32, pub sparseResidency16Samples: VkBool32, pub sparseResidencyAliased: VkBool32, pub variableMultisampleRate: VkBool32, pub inheritedQueries: VkBool32 }
impl Default for VkPhysicalDeviceFeatures { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceFeatures = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceFeatures2 { pub sType: VkStructureType, pub pNext: *mut c_void, pub features: VkPhysicalDeviceFeatures }
impl Default for VkPhysicalDeviceFeatures2 { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceFeatures2 = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceLimits { pub maxImageDimension1D: u32, pub maxImageDimension2D: u32, pub maxImageDimension3D: u32, pub maxImageDimensionCube: u32, pub maxImageArrayLayers: u32, pub maxTexelBufferElements: u32, pub maxUniformBufferRange: u32, pub maxStorageBufferRange: u32, pub maxPushConstantsSize: u32, pub maxMemoryAllocationCount: u32, pub maxSamplerAllocationCount: u32, pub bufferImageGranularity: VkDeviceSize, pub sparseAddressSpaceSize: VkDeviceSize, pub maxBoundDescriptorSets: u32, pub maxPerStageDescriptorSamplers: u32, pub maxPerStageDescriptorUniformBuffers: u32, pub maxPerStageDescriptorStorageBuffers: u32, pub maxPerStageDescriptorSampledImages: u32, pub maxPerStageDescriptorStorageImages: u32, pub maxPerStageDescriptorInputAttachments: u32, pub maxPerStageResources: u32, pub maxDescriptorSetSamplers: u32, pub maxDescriptorSetUniformBuffers: u32, pub maxDescriptorSetUniformBuffersDynamic: u32, pub maxDescriptorSetStorageBuffers: u32, pub maxDescriptorSetStorageBuffersDynamic: u32, pub maxDescriptorSetSampledImages: u32, pub maxDescriptorSetStorageImages: u32, pub maxDescriptorSetInputAttachments: u32, pub maxVertexInputAttributes: u32, pub maxVertexInputBindings: u32, pub maxVertexInputAttributeOffset: u32, pub maxVertexInputBindingStride: u32, pub maxVertexOutputComponents: u32, pub maxTessellationGenerationLevel: u32, pub maxTessellationPatchSize: u32, pub maxTessellationControlPerVertexInputComponents: u32, pub maxTessellationControlPerVertexOutputComponents: u32, pub maxTessellationControlPerPatchOutputComponents: u32, pub maxTessellationControlTotalOutputComponents: u32, pub maxTessellationEvaluationInputComponents: u32, pub maxTessellationEvaluationOutputComponents: u32, pub maxGeometryShaderInvocations: u32, pub maxGeometryInputComponents: u32, pub maxGeometryOutputComponents: u32, pub maxGeometryOutputVertices: u32, pub maxGeometryTotalOutputComponents: u32, pub maxFragmentInputComponents: u32, pub maxFragmentOutputAttachments: u32, pub maxFragmentDualSrcAttachments: u32, pub maxFragmentCombinedOutputResources: u32, pub maxComputeSharedMemorySize: u32, pub maxComputeWorkGroupCount: [u32; 3], pub maxComputeWorkGroupInvocations: u32, pub maxComputeWorkGroupSize: [u32; 3], pub subPixelPrecisionBits: u32, pub subTexelPrecisionBits: u32, pub mipmapPrecisionBits: u32, pub maxDrawIndexedIndexValue: u32, pub maxDrawIndirectCount: u32, pub maxSamplerLodBias: f32, pub maxSamplerAnisotropy: f32, pub maxViewports: u32, pub maxViewportDimensions: [u32; 2], pub viewportBoundsRange: [f32; 2], pub viewportSubPixelBits: u32, pub minMemoryMapAlignment: usize, pub minTexelBufferOffsetAlignment: VkDeviceSize, pub minUniformBufferOffsetAlignment: VkDeviceSize, pub minStorageBufferOffsetAlignment: VkDeviceSize, pub minTexelOffset: i32, pub maxTexelOffset: u32, pub minTexelGatherOffset: i32, pub maxTexelGatherOffset: u32, pub minInterpolationOffset: f32, pub maxInterpolationOffset: f32, pub subPixelInterpolationOffsetBits: u32, pub maxFramebufferWidth: u32, pub maxFramebufferHeight: u32, pub maxFramebufferLayers: u32, pub framebufferColorSampleCounts: VkSampleCountFlags, pub framebufferDepthSampleCounts: VkSampleCountFlags, pub framebufferStencilSampleCounts: VkSampleCountFlags, pub framebufferNoAttachmentsSampleCounts: VkSampleCountFlags, pub maxColorAttachments: u32, pub sampledImageColorSampleCounts: VkSampleCountFlags, pub sampledImageIntegerSampleCounts: VkSampleCountFlags, pub sampledImageDepthSampleCounts: VkSampleCountFlags, pub sampledImageStencilSampleCounts: VkSampleCountFlags, pub storageImageSampleCounts: VkSampleCountFlags, pub maxSampleMaskWords: u32, pub timestampComputeAndGraphics: VkBool32, pub timestampPeriod: f32, pub maxClipDistances: u32, pub maxCullDistances: u32, pub maxCombinedClipAndCullDistances: u32, pub discreteQueuePriorities: u32, pub pointSizeRange: [f32; 2], pub lineWidthRange: [f32; 2], pub pointSizeGranularity: f32, pub lineWidthGranularity: f32, pub strictLines: VkBool32, pub standardSampleLocations: VkBool32, pub optimalBufferCopyOffsetAlignment: VkDeviceSize, pub optimalBufferCopyRowPitchAlignment: VkDeviceSize, pub nonCoherentAtomSize: VkDeviceSize }
impl Default for VkPhysicalDeviceLimits { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceLimits = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceMemoryProperties { pub memoryTypeCount: u32, pub memoryTypes: [VkMemoryType; VK_MAX_MEMORY_TYPES as usize], pub memoryHeapCount: u32, pub memoryHeaps: [VkMemoryHeap; VK_MAX_MEMORY_HEAPS as usize] }
impl Default for VkPhysicalDeviceMemoryProperties { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceMemoryProperties = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceProperties { pub apiVersion: u32, pub driverVersion: u32, pub vendorID: u32, pub deviceID: u32, pub deviceType: VkPhysicalDeviceType, pub deviceName: [c_char; VK_MAX_PHYSICAL_DEVICE_NAME_SIZE as usize], pub pipelineCacheUUID: [u8; VK_UUID_SIZE as usize], pub limits: VkPhysicalDeviceLimits, pub sparseProperties: VkPhysicalDeviceSparseProperties }
impl Default for VkPhysicalDeviceProperties { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceProperties = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceSparseProperties { pub residencyStandard2DBlockShape: VkBool32, pub residencyStandard2DMultisampleBlockShape: VkBool32, pub residencyStandard3DBlockShape: VkBool32, pub residencyAlignedMipSize: VkBool32, pub residencyNonResidentStrict: VkBool32 }
impl Default for VkPhysicalDeviceSparseProperties { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceSparseProperties = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceSurfaceInfo2KHR { pub sType: VkStructureType, pub pNext: *const c_void, pub surface: VkSurfaceKHR }
impl Default for VkPhysicalDeviceSurfaceInfo2KHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceSurfaceInfo2KHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SURFACE_INFO_2_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT { pub sType: VkStructureType, pub pNext: *mut c_void, pub swapchainMaintenance1: VkBool32 }
impl Default for VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT; s } }
pub type VkPhysicalDeviceType = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceVideoFormatInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub imageUsage: VkImageUsageFlags }
impl Default for VkPhysicalDeviceVideoFormatInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceVideoFormatInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VIDEO_FORMAT_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceVulkan12Features { pub sType: VkStructureType, pub pNext: *mut c_void, pub samplerMirrorClampToEdge: VkBool32, pub drawIndirectCount: VkBool32, pub storageBuffer8BitAccess: VkBool32, pub uniformAndStorageBuffer8BitAccess: VkBool32, pub storagePushConstant8: VkBool32, pub shaderBufferInt64Atomics: VkBool32, pub shaderSharedInt64Atomics: VkBool32, pub shaderFloat16: VkBool32, pub shaderInt8: VkBool32, pub descriptorIndexing: VkBool32, pub shaderInputAttachmentArrayDynamicIndexing: VkBool32, pub shaderUniformTexelBufferArrayDynamicIndexing: VkBool32, pub shaderStorageTexelBufferArrayDynamicIndexing: VkBool32, pub shaderUniformBufferArrayNonUniformIndexing: VkBool32, pub shaderSampledImageArrayNonUniformIndexing: VkBool32, pub shaderStorageBufferArrayNonUniformIndexing: VkBool32, pub shaderStorageImageArrayNonUniformIndexing: VkBool32, pub shaderInputAttachmentArrayNonUniformIndexing: VkBool32, pub shaderUniformTexelBufferArrayNonUniformIndexing: VkBool32, pub shaderStorageTexelBufferArrayNonUniformIndexing: VkBool32, pub descriptorBindingUniformBufferUpdateAfterBind: VkBool32, pub descriptorBindingSampledImageUpdateAfterBind: VkBool32, pub descriptorBindingStorageImageUpdateAfterBind: VkBool32, pub descriptorBindingStorageBufferUpdateAfterBind: VkBool32, pub descriptorBindingUniformTexelBufferUpdateAfterBind: VkBool32, pub descriptorBindingStorageTexelBufferUpdateAfterBind: VkBool32, pub descriptorBindingUpdateUnusedWhilePending: VkBool32, pub descriptorBindingPartiallyBound: VkBool32, pub descriptorBindingVariableDescriptorCount: VkBool32, pub runtimeDescriptorArray: VkBool32, pub samplerFilterMinmax: VkBool32, pub scalarBlockLayout: VkBool32, pub imagelessFramebuffer: VkBool32, pub uniformBufferStandardLayout: VkBool32, pub shaderSubgroupExtendedTypes: VkBool32, pub separateDepthStencilLayouts: VkBool32, pub hostQueryReset: VkBool32, pub timelineSemaphore: VkBool32, pub bufferDeviceAddress: VkBool32, pub bufferDeviceAddressCaptureReplay: VkBool32, pub bufferDeviceAddressMultiDevice: VkBool32, pub vulkanMemoryModel: VkBool32, pub vulkanMemoryModelDeviceScope: VkBool32, pub vulkanMemoryModelAvailabilityVisibilityChains: VkBool32, pub shaderOutputViewportIndex: VkBool32, pub shaderOutputLayer: VkBool32, pub subgroupBroadcastDynamicId: VkBool32 }
impl Default for VkPhysicalDeviceVulkan12Features { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceVulkan12Features = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPhysicalDeviceVulkan13Features { pub sType: VkStructureType, pub pNext: *mut c_void, pub robustImageAccess: VkBool32, pub inlineUniformBlock: VkBool32, pub descriptorBindingInlineUniformBlockUpdateAfterBind: VkBool32, pub pipelineCreationCacheControl: VkBool32, pub privateData: VkBool32, pub shaderDemoteToHelperInvocation: VkBool32, pub shaderTerminateInvocation: VkBool32, pub subgroupSizeControl: VkBool32, pub computeFullSubgroups: VkBool32, pub synchronization2: VkBool32, pub textureCompressionASTC_HDR: VkBool32, pub shaderZeroInitializeWorkgroupMemory: VkBool32, pub dynamicRendering: VkBool32, pub shaderIntegerDotProduct: VkBool32, pub maintenance4: VkBool32 }
impl Default for VkPhysicalDeviceVulkan13Features { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPhysicalDeviceVulkan13Features = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkPipeline(pub u64);
pub type VkPipelineBindPoint = i32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkPipelineCache(pub u64);
pub type VkPipelineCacheCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineCacheCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineCacheCreateFlags, pub initialDataSize: usize, pub pInitialData: *const c_void }
impl Default for VkPipelineCacheCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineCacheCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_CACHE_CREATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineColorBlendAttachmentState { pub blendEnable: VkBool32, pub srcColorBlendFactor: VkBlendFactor, pub dstColorBlendFactor: VkBlendFactor, pub colorBlendOp: VkBlendOp, pub srcAlphaBlendFactor: VkBlendFactor, pub dstAlphaBlendFactor: VkBlendFactor, pub alphaBlendOp: VkBlendOp, pub colorWriteMask: VkColorComponentFlags }
impl Default for VkPipelineColorBlendAttachmentState { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineColorBlendAttachmentState = unsafe { std::mem::zeroed() }; s } }
pub type VkPipelineColorBlendStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineColorBlendStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineColorBlendStateCreateFlags, pub logicOpEnable: VkBool32, pub logicOp: VkLogicOp, pub attachmentCount: u32, pub pAttachments: *const VkPipelineColorBlendAttachmentState, pub blendConstants: [f32; 4] }
impl Default for VkPipelineColorBlendStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineColorBlendStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO; s } }
pub type VkPipelineCreateFlags = VkFlags;
pub type VkPipelineDepthStencilStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineDepthStencilStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineDepthStencilStateCreateFlags, pub depthTestEnable: VkBool32, pub depthWriteEnable: VkBool32, pub depthCompareOp: VkCompareOp, pub depthBoundsTestEnable: VkBool32, pub stencilTestEnable: VkBool32, pub front: VkStencilOpState, pub back: VkStencilOpState, pub minDepthBounds: f32, pub maxDepthBounds: f32 }
impl Default for VkPipelineDepthStencilStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineDepthStencilStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO; s } }
pub type VkPipelineDynamicStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineDynamicStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineDynamicStateCreateFlags, pub dynamicStateCount: u32, pub pDynamicStates: *const VkDynamicState }
impl Default for VkPipelineDynamicStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineDynamicStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO; s } }
pub type VkPipelineInputAssemblyStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineInputAssemblyStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineInputAssemblyStateCreateFlags, pub topology: VkPrimitiveTopology, pub primitiveRestartEnable: VkBool32 }
impl Default for VkPipelineInputAssemblyStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineInputAssemblyStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkPipelineLayout(pub u64);
pub type VkPipelineLayoutCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineLayoutCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineLayoutCreateFlags, pub setLayoutCount: u32, pub pSetLayouts: *const VkDescriptorSetLayout, pub pushConstantRangeCount: u32, pub pPushConstantRanges: *const VkPushConstantRange }
impl Default for VkPipelineLayoutCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineLayoutCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO; s } }
pub type VkPipelineMultisampleStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineMultisampleStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineMultisampleStateCreateFlags, pub rasterizationSamples: VkSampleCountFlagBits, pub sampleShadingEnable: VkBool32, pub minSampleShading: f32, pub pSampleMask: *const VkSampleMask, pub alphaToCoverageEnable: VkBool32, pub alphaToOneEnable: VkBool32 }
impl Default for VkPipelineMultisampleStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineMultisampleStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO; s } }
pub type VkPipelineRasterizationStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineRasterizationStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineRasterizationStateCreateFlags, pub depthClampEnable: VkBool32, pub rasterizerDiscardEnable: VkBool32, pub polygonMode: VkPolygonMode, pub cullMode: VkCullModeFlags, pub frontFace: VkFrontFace, pub depthBiasEnable: VkBool32, pub depthBiasConstantFactor: f32, pub depthBiasClamp: f32, pub depthBiasSlopeFactor: f32, pub lineWidth: f32 }
impl Default for VkPipelineRasterizationStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineRasterizationStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineRenderingCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub viewMask: u32, pub colorAttachmentCount: u32, pub pColorAttachmentFormats: *const VkFormat, pub depthAttachmentFormat: VkFormat, pub stencilAttachmentFormat: VkFormat }
impl Default for VkPipelineRenderingCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineRenderingCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO; s } }
pub type VkPipelineShaderStageCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineShaderStageCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineShaderStageCreateFlags, pub stage: VkShaderStageFlagBits, pub module: VkShaderModule, pub pName: *const c_char, pub pSpecializationInfo: *const VkSpecializationInfo }
impl Default for VkPipelineShaderStageCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineShaderStageCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO; s } }
pub type VkPipelineStageFlagBits = u32;
pub type VkPipelineStageFlagBits2 = VkFlags64;
pub type VkPipelineStageFlags2 = VkFlags64;
pub type VkPipelineTessellationStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineTessellationStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineTessellationStateCreateFlags, pub patchControlPoints: u32 }
impl Default for VkPipelineTessellationStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineTessellationStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_TESSELLATION_STATE_CREATE_INFO; s } }
pub type VkPipelineVertexInputStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineVertexInputStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineVertexInputStateCreateFlags, pub vertexBindingDescriptionCount: u32, pub pVertexBindingDescriptions: *const VkVertexInputBindingDescription, pub vertexAttributeDescriptionCount: u32, pub pVertexAttributeDescriptions: *const VkVertexInputAttributeDescription }
impl Default for VkPipelineVertexInputStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineVertexInputStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO; s } }
pub type VkPipelineViewportStateCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPipelineViewportStateCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkPipelineViewportStateCreateFlags, pub viewportCount: u32, pub pViewports: *const VkViewport, pub scissorCount: u32, pub pScissors: *const VkRect2D }
impl Default for VkPipelineViewportStateCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPipelineViewportStateCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO; s } }
pub type VkPolygonMode = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPresentInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub waitSemaphoreCount: u32, pub pWaitSemaphores: *const VkSemaphore, pub swapchainCount: u32, pub pSwapchains: *const VkSwapchainKHR, pub pImageIndices: *const u32, pub pResults: *mut VkResult }
impl Default for VkPresentInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPresentInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_PRESENT_INFO_KHR; s } }
pub type VkPresentModeKHR = i32;
pub type VkPrimitiveTopology = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkPushConstantRange { pub stageFlags: VkShaderStageFlags, pub offset: u32, pub size: u32 }
impl Default for VkPushConstantRange { fn default() -> Self { #[allow(unused_mut)] let mut s: VkPushConstantRange = unsafe { std::mem::zeroed() }; s } }
pub type VkQueryControlFlags = VkFlags;
pub type VkQueryPipelineStatisticFlags = VkFlags;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkQueryPool(pub u64);
pub type VkQueryPoolCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkQueryPoolCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkQueryPoolCreateFlags, pub queryType: VkQueryType, pub queryCount: u32, pub pipelineStatistics: VkQueryPipelineStatisticFlags }
impl Default for VkQueryPoolCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkQueryPoolCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO; s } }
pub type VkQueryResultFlagBits = u32;
pub type VkQueryResultFlags = VkFlags;
pub type VkQueryType = i32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkQueue(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkQueueFamilyProperties { pub queueFlags: VkQueueFlags, pub queueCount: u32, pub timestampValidBits: u32, pub minImageTransferGranularity: VkExtent3D }
impl Default for VkQueueFamilyProperties { fn default() -> Self { #[allow(unused_mut)] let mut s: VkQueueFamilyProperties = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkQueueFamilyProperties2 { pub sType: VkStructureType, pub pNext: *mut c_void, pub queueFamilyProperties: VkQueueFamilyProperties }
impl Default for VkQueueFamilyProperties2 { fn default() -> Self { #[allow(unused_mut)] let mut s: VkQueueFamilyProperties2 = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_QUEUE_FAMILY_PROPERTIES_2; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkQueueFamilyVideoPropertiesKHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub videoCodecOperations: VkVideoCodecOperationFlagsKHR }
impl Default for VkQueueFamilyVideoPropertiesKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkQueueFamilyVideoPropertiesKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_QUEUE_FAMILY_VIDEO_PROPERTIES_KHR; s } }
pub type VkQueueFlagBits = u32;
pub type VkQueueFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkRect2D { pub offset: VkOffset2D, pub extent: VkExtent2D }
impl Default for VkRect2D { fn default() -> Self { #[allow(unused_mut)] let mut s: VkRect2D = unsafe { std::mem::zeroed() }; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkRenderPass(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkRenderingAttachmentInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub imageView: VkImageView, pub imageLayout: VkImageLayout, pub resolveMode: VkResolveModeFlagBits, pub resolveImageView: VkImageView, pub resolveImageLayout: VkImageLayout, pub loadOp: VkAttachmentLoadOp, pub storeOp: VkAttachmentStoreOp, pub clearValue: VkClearValue }
impl Default for VkRenderingAttachmentInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkRenderingAttachmentInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO; s } }
pub type VkRenderingFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkRenderingInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkRenderingFlags, pub renderArea: VkRect2D, pub layerCount: u32, pub viewMask: u32, pub colorAttachmentCount: u32, pub pColorAttachments: *const VkRenderingAttachmentInfo, pub pDepthAttachment: *const VkRenderingAttachmentInfo, pub pStencilAttachment: *const VkRenderingAttachmentInfo }
impl Default for VkRenderingInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkRenderingInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_RENDERING_INFO; s } }
pub type VkResolveModeFlagBits = u32;
pub type VkResult = i32;
pub type VkSampleCountFlagBits = u32;
pub type VkSampleCountFlags = VkFlags;
pub type VkSampleMask = u32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkSampler(pub u64);
pub type VkSamplerAddressMode = i32;
pub type VkSamplerCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSamplerCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkSamplerCreateFlags, pub magFilter: VkFilter, pub minFilter: VkFilter, pub mipmapMode: VkSamplerMipmapMode, pub addressModeU: VkSamplerAddressMode, pub addressModeV: VkSamplerAddressMode, pub addressModeW: VkSamplerAddressMode, pub mipLodBias: f32, pub anisotropyEnable: VkBool32, pub maxAnisotropy: f32, pub compareEnable: VkBool32, pub compareOp: VkCompareOp, pub minLod: f32, pub maxLod: f32, pub borderColor: VkBorderColor, pub unnormalizedCoordinates: VkBool32 }
impl Default for VkSamplerCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSamplerCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO; s } }
pub type VkSamplerMipmapMode = i32;
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkSemaphore(pub u64);
pub type VkSemaphoreCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSemaphoreCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkSemaphoreCreateFlags }
impl Default for VkSemaphoreCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSemaphoreCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSemaphoreSubmitInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub semaphore: VkSemaphore, pub value: u64, pub stageMask: VkPipelineStageFlags2, pub deviceIndex: u32 }
impl Default for VkSemaphoreSubmitInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSemaphoreSubmitInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO; s } }
pub type VkSemaphoreType = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSemaphoreTypeCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub semaphoreType: VkSemaphoreType, pub initialValue: u64 }
impl Default for VkSemaphoreTypeCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSemaphoreTypeCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SEMAPHORE_TYPE_CREATE_INFO; s } }
pub type VkSemaphoreWaitFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSemaphoreWaitInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkSemaphoreWaitFlags, pub semaphoreCount: u32, pub pSemaphores: *const VkSemaphore, pub pValues: *const u64 }
impl Default for VkSemaphoreWaitInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSemaphoreWaitInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SEMAPHORE_WAIT_INFO; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkShaderModule(pub u64);
pub type VkShaderModuleCreateFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkShaderModuleCreateInfo { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkShaderModuleCreateFlags, pub codeSize: usize, pub pCode: *const u32 }
impl Default for VkShaderModuleCreateInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkShaderModuleCreateInfo = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO; s } }
pub type VkShaderStageFlagBits = u32;
pub type VkShaderStageFlags = VkFlags;
pub type VkSharingMode = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSpecializationInfo { pub mapEntryCount: u32, pub pMapEntries: *const VkSpecializationMapEntry, pub dataSize: usize, pub pData: *const c_void }
impl Default for VkSpecializationInfo { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSpecializationInfo = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSpecializationMapEntry { pub constantID: u32, pub offset: u32, pub size: usize }
impl Default for VkSpecializationMapEntry { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSpecializationMapEntry = unsafe { std::mem::zeroed() }; s } }
pub type VkStencilOp = i32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkStencilOpState { pub failOp: VkStencilOp, pub passOp: VkStencilOp, pub depthFailOp: VkStencilOp, pub compareOp: VkCompareOp, pub compareMask: u32, pub writeMask: u32, pub reference: u32 }
impl Default for VkStencilOpState { fn default() -> Self { #[allow(unused_mut)] let mut s: VkStencilOpState = unsafe { std::mem::zeroed() }; s } }
pub type VkStructureType = i32;
pub type VkSubmitFlags = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSubmitInfo2 { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkSubmitFlags, pub waitSemaphoreInfoCount: u32, pub pWaitSemaphoreInfos: *const VkSemaphoreSubmitInfo, pub commandBufferInfoCount: u32, pub pCommandBufferInfos: *const VkCommandBufferSubmitInfo, pub signalSemaphoreInfoCount: u32, pub pSignalSemaphoreInfos: *const VkSemaphoreSubmitInfo }
impl Default for VkSubmitInfo2 { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSubmitInfo2 = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO_2; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSurfaceCapabilities2KHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub surfaceCapabilities: VkSurfaceCapabilitiesKHR }
impl Default for VkSurfaceCapabilities2KHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSurfaceCapabilities2KHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SURFACE_CAPABILITIES_2_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSurfaceCapabilitiesKHR { pub minImageCount: u32, pub maxImageCount: u32, pub currentExtent: VkExtent2D, pub minImageExtent: VkExtent2D, pub maxImageExtent: VkExtent2D, pub maxImageArrayLayers: u32, pub supportedTransforms: VkSurfaceTransformFlagsKHR, pub currentTransform: VkSurfaceTransformFlagBitsKHR, pub supportedCompositeAlpha: VkCompositeAlphaFlagsKHR, pub supportedUsageFlags: VkImageUsageFlags }
impl Default for VkSurfaceCapabilitiesKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSurfaceCapabilitiesKHR = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSurfaceFormatKHR { pub format: VkFormat, pub colorSpace: VkColorSpaceKHR }
impl Default for VkSurfaceFormatKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSurfaceFormatKHR = unsafe { std::mem::zeroed() }; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkSurfaceKHR(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSurfacePresentModeCompatibilityEXT { pub sType: VkStructureType, pub pNext: *mut c_void, pub presentModeCount: u32, pub pPresentModes: *mut VkPresentModeKHR }
impl Default for VkSurfacePresentModeCompatibilityEXT { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSurfacePresentModeCompatibilityEXT = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SURFACE_PRESENT_MODE_COMPATIBILITY_EXT; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSurfacePresentModeEXT { pub sType: VkStructureType, pub pNext: *mut c_void, pub presentMode: VkPresentModeKHR }
impl Default for VkSurfacePresentModeEXT { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSurfacePresentModeEXT = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SURFACE_PRESENT_MODE_EXT; s } }
pub type VkSurfaceTransformFlagBitsKHR = u32;
pub type VkSurfaceTransformFlagsKHR = VkFlags;
pub type VkSwapchainCreateFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSwapchainCreateInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkSwapchainCreateFlagsKHR, pub surface: VkSurfaceKHR, pub minImageCount: u32, pub imageFormat: VkFormat, pub imageColorSpace: VkColorSpaceKHR, pub imageExtent: VkExtent2D, pub imageArrayLayers: u32, pub imageUsage: VkImageUsageFlags, pub imageSharingMode: VkSharingMode, pub queueFamilyIndexCount: u32, pub pQueueFamilyIndices: *const u32, pub preTransform: VkSurfaceTransformFlagBitsKHR, pub compositeAlpha: VkCompositeAlphaFlagBitsKHR, pub presentMode: VkPresentModeKHR, pub clipped: VkBool32, pub oldSwapchain: VkSwapchainKHR }
impl Default for VkSwapchainCreateInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSwapchainCreateInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkSwapchainKHR(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSwapchainPresentModeInfoEXT { pub sType: VkStructureType, pub pNext: *mut c_void, pub swapchainCount: u32, pub pPresentModes: *const VkPresentModeKHR }
impl Default for VkSwapchainPresentModeInfoEXT { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSwapchainPresentModeInfoEXT = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_MODE_INFO_EXT; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkSwapchainPresentModesCreateInfoEXT { pub sType: VkStructureType, pub pNext: *mut c_void, pub presentModeCount: u32, pub pPresentModes: *const VkPresentModeKHR }
impl Default for VkSwapchainPresentModesCreateInfoEXT { fn default() -> Self { #[allow(unused_mut)] let mut s: VkSwapchainPresentModesCreateInfoEXT = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_MODES_CREATE_INFO_EXT; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVertexInputAttributeDescription { pub location: u32, pub binding: u32, pub format: VkFormat, pub offset: u32 }
impl Default for VkVertexInputAttributeDescription { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVertexInputAttributeDescription = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVertexInputBindingDescription { pub binding: u32, pub stride: u32, pub inputRate: VkVertexInputRate }
impl Default for VkVertexInputBindingDescription { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVertexInputBindingDescription = unsafe { std::mem::zeroed() }; s } }
pub type VkVertexInputRate = i32;
pub type VkVideoBeginCodingFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoBeginCodingInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkVideoBeginCodingFlagsKHR, pub videoSession: VkVideoSessionKHR, pub videoSessionParameters: VkVideoSessionParametersKHR, pub referenceSlotCount: u32, pub pReferenceSlots: *const VkVideoReferenceSlotInfoKHR }
impl Default for VkVideoBeginCodingInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoBeginCodingInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_BEGIN_CODING_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoCapabilitiesKHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub flags: VkVideoCapabilityFlagsKHR, pub minBitstreamBufferOffsetAlignment: VkDeviceSize, pub minBitstreamBufferSizeAlignment: VkDeviceSize, pub pictureAccessGranularity: VkExtent2D, pub minCodedExtent: VkExtent2D, pub maxCodedExtent: VkExtent2D, pub maxDpbSlots: u32, pub maxActiveReferencePictures: u32, pub stdHeaderVersion: VkExtensionProperties }
impl Default for VkVideoCapabilitiesKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoCapabilitiesKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_CAPABILITIES_KHR; s } }
pub type VkVideoCapabilityFlagsKHR = VkFlags;
pub type VkVideoChromaSubsamplingFlagBitsKHR = u32;
pub type VkVideoChromaSubsamplingFlagsKHR = VkFlags;
pub type VkVideoCodecOperationFlagBitsKHR = u32;
pub type VkVideoCodecOperationFlagsKHR = VkFlags;
pub type VkVideoCodingControlFlagBitsKHR = u32;
pub type VkVideoCodingControlFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoCodingControlInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkVideoCodingControlFlagsKHR }
impl Default for VkVideoCodingControlInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoCodingControlInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_CODING_CONTROL_INFO_KHR; s } }
pub type VkVideoComponentBitDepthFlagBitsKHR = u32;
pub type VkVideoComponentBitDepthFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeCapabilitiesKHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub flags: VkVideoDecodeCapabilityFlagsKHR }
impl Default for VkVideoDecodeCapabilitiesKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeCapabilitiesKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_CAPABILITIES_KHR; s } }
pub type VkVideoDecodeCapabilityFlagBitsKHR = u32;
pub type VkVideoDecodeCapabilityFlagsKHR = VkFlags;
pub type VkVideoDecodeFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH264CapabilitiesKHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub maxLevelIdc: StdVideoH264LevelIdc, pub fieldOffsetGranularity: VkOffset2D }
impl Default for VkVideoDecodeH264CapabilitiesKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH264CapabilitiesKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_CAPABILITIES_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH264DpbSlotInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub pStdReferenceInfo: *const StdVideoDecodeH264ReferenceInfo }
impl Default for VkVideoDecodeH264DpbSlotInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH264DpbSlotInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_DPB_SLOT_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH264PictureInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub pStdPictureInfo: *const StdVideoDecodeH264PictureInfo, pub sliceCount: u32, pub pSliceOffsets: *const u32 }
impl Default for VkVideoDecodeH264PictureInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH264PictureInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_PICTURE_INFO_KHR; s } }
pub type VkVideoDecodeH264PictureLayoutFlagBitsKHR = u32;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH264ProfileInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub stdProfileIdc: StdVideoH264ProfileIdc, pub pictureLayout: VkVideoDecodeH264PictureLayoutFlagBitsKHR }
impl Default for VkVideoDecodeH264ProfileInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH264ProfileInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_PROFILE_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH264SessionParametersAddInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub stdSPSCount: u32, pub pStdSPSs: *const StdVideoH264SequenceParameterSet, pub stdPPSCount: u32, pub pStdPPSs: *const StdVideoH264PictureParameterSet }
impl Default for VkVideoDecodeH264SessionParametersAddInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH264SessionParametersAddInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_SESSION_PARAMETERS_ADD_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH264SessionParametersCreateInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub maxStdSPSCount: u32, pub maxStdPPSCount: u32, pub pParametersAddInfo: *const VkVideoDecodeH264SessionParametersAddInfoKHR }
impl Default for VkVideoDecodeH264SessionParametersCreateInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH264SessionParametersCreateInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H264_SESSION_PARAMETERS_CREATE_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH265CapabilitiesKHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub maxLevelIdc: StdVideoH265LevelIdc }
impl Default for VkVideoDecodeH265CapabilitiesKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH265CapabilitiesKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_CAPABILITIES_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH265DpbSlotInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub pStdReferenceInfo: *const StdVideoDecodeH265ReferenceInfo }
impl Default for VkVideoDecodeH265DpbSlotInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH265DpbSlotInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_DPB_SLOT_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH265PictureInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub pStdPictureInfo: *mut StdVideoDecodeH265PictureInfo, pub sliceSegmentCount: u32, pub pSliceSegmentOffsets: *const u32 }
impl Default for VkVideoDecodeH265PictureInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH265PictureInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_PICTURE_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH265ProfileInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub stdProfileIdc: StdVideoH265ProfileIdc }
impl Default for VkVideoDecodeH265ProfileInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH265ProfileInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_PROFILE_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH265SessionParametersAddInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub stdVPSCount: u32, pub pStdVPSs: *const StdVideoH265VideoParameterSet, pub stdSPSCount: u32, pub pStdSPSs: *const StdVideoH265SequenceParameterSet, pub stdPPSCount: u32, pub pStdPPSs: *const StdVideoH265PictureParameterSet }
impl Default for VkVideoDecodeH265SessionParametersAddInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH265SessionParametersAddInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_SESSION_PARAMETERS_ADD_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeH265SessionParametersCreateInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub maxStdVPSCount: u32, pub maxStdSPSCount: u32, pub maxStdPPSCount: u32, pub pParametersAddInfo: *const VkVideoDecodeH265SessionParametersAddInfoKHR }
impl Default for VkVideoDecodeH265SessionParametersCreateInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeH265SessionParametersCreateInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_H265_SESSION_PARAMETERS_CREATE_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoDecodeInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkVideoDecodeFlagsKHR, pub srcBuffer: VkBuffer, pub srcBufferOffset: VkDeviceSize, pub srcBufferRange: VkDeviceSize, pub dstPictureResource: VkVideoPictureResourceInfoKHR, pub pSetupReferenceSlot: *const VkVideoReferenceSlotInfoKHR, pub referenceSlotCount: u32, pub pReferenceSlots: *const VkVideoReferenceSlotInfoKHR }
impl Default for VkVideoDecodeInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoDecodeInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_DECODE_INFO_KHR; s } }
pub type VkVideoEndCodingFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoEndCodingInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkVideoEndCodingFlagsKHR }
impl Default for VkVideoEndCodingInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoEndCodingInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_END_CODING_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoFormatPropertiesKHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub format: VkFormat, pub componentMapping: VkComponentMapping, pub imageCreateFlags: VkImageCreateFlags, pub imageType: VkImageType, pub imageTiling: VkImageTiling, pub imageUsageFlags: VkImageUsageFlags }
impl Default for VkVideoFormatPropertiesKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoFormatPropertiesKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_FORMAT_PROPERTIES_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoPictureResourceInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub codedOffset: VkOffset2D, pub codedExtent: VkExtent2D, pub baseArrayLayer: u32, pub imageViewBinding: VkImageView }
impl Default for VkVideoPictureResourceInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoPictureResourceInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_PICTURE_RESOURCE_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoProfileInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub videoCodecOperation: VkVideoCodecOperationFlagBitsKHR, pub chromaSubsampling: VkVideoChromaSubsamplingFlagsKHR, pub lumaBitDepth: VkVideoComponentBitDepthFlagsKHR, pub chromaBitDepth: VkVideoComponentBitDepthFlagsKHR }
impl Default for VkVideoProfileInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoProfileInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_PROFILE_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoProfileListInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub profileCount: u32, pub pProfiles: *const VkVideoProfileInfoKHR }
impl Default for VkVideoProfileListInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoProfileListInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_PROFILE_LIST_INFO_KHR; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoReferenceSlotInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub slotIndex: i32, pub pPictureResource: *const VkVideoPictureResourceInfoKHR }
impl Default for VkVideoReferenceSlotInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoReferenceSlotInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_REFERENCE_SLOT_INFO_KHR; s } }
pub type VkVideoSessionCreateFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoSessionCreateInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub queueFamilyIndex: u32, pub flags: VkVideoSessionCreateFlagsKHR, pub pVideoProfile: *const VkVideoProfileInfoKHR, pub pictureFormat: VkFormat, pub maxCodedExtent: VkExtent2D, pub referencePictureFormat: VkFormat, pub maxDpbSlots: u32, pub maxActiveReferencePictures: u32, pub pStdHeaderVersion: *const VkExtensionProperties }
impl Default for VkVideoSessionCreateInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoSessionCreateInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_SESSION_CREATE_INFO_KHR; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkVideoSessionKHR(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoSessionMemoryRequirementsKHR { pub sType: VkStructureType, pub pNext: *mut c_void, pub memoryBindIndex: u32, pub memoryRequirements: VkMemoryRequirements }
impl Default for VkVideoSessionMemoryRequirementsKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoSessionMemoryRequirementsKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_SESSION_MEMORY_REQUIREMENTS_KHR; s } }
pub type VkVideoSessionParametersCreateFlagsKHR = VkFlags;
#[repr(C)] #[derive(Clone, Copy)] pub struct VkVideoSessionParametersCreateInfoKHR { pub sType: VkStructureType, pub pNext: *const c_void, pub flags: VkVideoSessionParametersCreateFlagsKHR, pub videoSessionParametersTemplate: VkVideoSessionParametersKHR, pub videoSession: VkVideoSessionKHR }
impl Default for VkVideoSessionParametersCreateInfoKHR { fn default() -> Self { #[allow(unused_mut)] let mut s: VkVideoSessionParametersCreateInfoKHR = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_VIDEO_SESSION_PARAMETERS_CREATE_INFO_KHR; s } }
#[repr(transparent)] #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)] pub struct VkVideoSessionParametersKHR(pub u64);
#[repr(C)] #[derive(Clone, Copy)] pub struct VkViewport { pub x: f32, pub y: f32, pub width: f32, pub height: f32, pub minDepth: f32, pub maxDepth: f32 }
impl Default for VkViewport { fn default() -> Self { #[allow(unused_mut)] let mut s: VkViewport = unsafe { std::mem::zeroed() }; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkWriteDescriptorSet { pub sType: VkStructureType, pub pNext: *const c_void, pub dstSet: VkDescriptorSet, pub dstBinding: u32, pub dstArrayElement: u32, pub descriptorCount: u32, pub descriptorType: VkDescriptorType, pub pImageInfo: *const VkDescriptorImageInfo, pub pBufferInfo: *const VkDescriptorBufferInfo, pub pTexelBufferView: *const VkBufferView }
impl Default for VkWriteDescriptorSet { fn default() -> Self { #[allow(unused_mut)] let mut s: VkWriteDescriptorSet = unsafe { std::mem::zeroed() }; s.sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET; s } }
#[repr(C)] #[derive(Clone, Copy)] pub struct VkXYColorEXT { pub x: f32, pub y: f32 }
impl Default for VkXYColorEXT { fn default() -> Self { #[allow(unused_mut)] let mut s: VkXYColorEXT = unsafe { std::mem::zeroed() }; s } }
/// The functions, found when the program runs. The callers keep the rules of the Vulkan specification.
#[derive(Clone, Copy)]
pub struct Api { p_vkAcquireNextImageKHR: unsafe extern "C" fn(VkDevice, VkSwapchainKHR, u64, VkSemaphore, VkFence, *mut u32) -> VkResult, p_vkAllocateCommandBuffers: unsafe extern "C" fn(VkDevice, *const VkCommandBufferAllocateInfo, *mut VkCommandBuffer) -> VkResult, p_vkAllocateMemory: unsafe extern "C" fn(VkDevice, *const VkMemoryAllocateInfo, *const VkAllocationCallbacks, *mut VkDeviceMemory) -> VkResult, p_vkBeginCommandBuffer: unsafe extern "C" fn(VkCommandBuffer, *const VkCommandBufferBeginInfo) -> VkResult, p_vkBindBufferMemory: unsafe extern "C" fn(VkDevice, VkBuffer, VkDeviceMemory, VkDeviceSize) -> VkResult, p_vkBindImageMemory: unsafe extern "C" fn(VkDevice, VkImage, VkDeviceMemory, VkDeviceSize) -> VkResult, p_vkBindVideoSessionMemoryKHR: unsafe extern "C" fn(VkDevice, VkVideoSessionKHR, u32, *const VkBindVideoSessionMemoryInfoKHR) -> VkResult, p_vkCmdBeginRendering: unsafe extern "C" fn(VkCommandBuffer, *const VkRenderingInfo), p_vkCmdBeginVideoCodingKHR: unsafe extern "C" fn(VkCommandBuffer, *const VkVideoBeginCodingInfoKHR), p_vkCmdBindIndexBuffer: unsafe extern "C" fn(VkCommandBuffer, VkBuffer, VkDeviceSize, VkIndexType), p_vkCmdBindPipeline: unsafe extern "C" fn(VkCommandBuffer, VkPipelineBindPoint, VkPipeline), p_vkCmdBindVertexBuffers: unsafe extern "C" fn(VkCommandBuffer, u32, u32, *const VkBuffer, *const VkDeviceSize), p_vkCmdClearColorImage: unsafe extern "C" fn(VkCommandBuffer, VkImage, VkImageLayout, *const VkClearColorValue, u32, *const VkImageSubresourceRange), p_vkCmdClearDepthStencilImage: unsafe extern "C" fn(VkCommandBuffer, VkImage, VkImageLayout, *const VkClearDepthStencilValue, u32, *const VkImageSubresourceRange), p_vkCmdControlVideoCodingKHR: unsafe extern "C" fn(VkCommandBuffer, *const VkVideoCodingControlInfoKHR), p_vkCmdCopyBuffer: unsafe extern "C" fn(VkCommandBuffer, VkBuffer, VkBuffer, u32, *const VkBufferCopy), p_vkCmdCopyBufferToImage: unsafe extern "C" fn(VkCommandBuffer, VkBuffer, VkImage, VkImageLayout, u32, *const VkBufferImageCopy), p_vkCmdCopyImage: unsafe extern "C" fn(VkCommandBuffer, VkImage, VkImageLayout, VkImage, VkImageLayout, u32, *const VkImageCopy), p_vkCmdCopyImageToBuffer: unsafe extern "C" fn(VkCommandBuffer, VkImage, VkImageLayout, VkBuffer, u32, *const VkBufferImageCopy), p_vkCmdDecodeVideoKHR: unsafe extern "C" fn(VkCommandBuffer, *const VkVideoDecodeInfoKHR), p_vkCmdDispatch: unsafe extern "C" fn(VkCommandBuffer, u32, u32, u32), p_vkCmdDraw: unsafe extern "C" fn(VkCommandBuffer, u32, u32, u32, u32), p_vkCmdDrawIndexed: unsafe extern "C" fn(VkCommandBuffer, u32, u32, u32, i32, u32), p_vkCmdEndRendering: unsafe extern "C" fn(VkCommandBuffer), p_vkCmdEndVideoCodingKHR: unsafe extern "C" fn(VkCommandBuffer, *const VkVideoEndCodingInfoKHR), p_vkCmdPipelineBarrier2: unsafe extern "C" fn(VkCommandBuffer, *const VkDependencyInfo), p_vkCmdPushConstants: unsafe extern "C" fn(VkCommandBuffer, VkPipelineLayout, VkShaderStageFlags, u32, u32, *const c_void), p_vkCmdPushDescriptorSetKHR: unsafe extern "C" fn(VkCommandBuffer, VkPipelineBindPoint, VkPipelineLayout, u32, u32, *const VkWriteDescriptorSet), p_vkCmdResetQueryPool: unsafe extern "C" fn(VkCommandBuffer, VkQueryPool, u32, u32), p_vkCmdResolveImage: unsafe extern "C" fn(VkCommandBuffer, VkImage, VkImageLayout, VkImage, VkImageLayout, u32, *const VkImageResolve), p_vkCmdSetDepthCompareOp: unsafe extern "C" fn(VkCommandBuffer, VkCompareOp), p_vkCmdSetDepthWriteEnable: unsafe extern "C" fn(VkCommandBuffer, VkBool32), p_vkCmdSetScissor: unsafe extern "C" fn(VkCommandBuffer, u32, u32, *const VkRect2D), p_vkCmdSetViewport: unsafe extern "C" fn(VkCommandBuffer, u32, u32, *const VkViewport), p_vkCmdWriteTimestamp: unsafe extern "C" fn(VkCommandBuffer, VkPipelineStageFlagBits, VkQueryPool, u32), p_vkCreateBuffer: unsafe extern "C" fn(VkDevice, *const VkBufferCreateInfo, *const VkAllocationCallbacks, *mut VkBuffer) -> VkResult, p_vkCreateCommandPool: unsafe extern "C" fn(VkDevice, *const VkCommandPoolCreateInfo, *const VkAllocationCallbacks, *mut VkCommandPool) -> VkResult, p_vkCreateComputePipelines: unsafe extern "C" fn(VkDevice, VkPipelineCache, u32, *const VkComputePipelineCreateInfo, *const VkAllocationCallbacks, *mut VkPipeline) -> VkResult, p_vkCreateDescriptorSetLayout: unsafe extern "C" fn(VkDevice, *const VkDescriptorSetLayoutCreateInfo, *const VkAllocationCallbacks, *mut VkDescriptorSetLayout) -> VkResult, p_vkCreateDevice: unsafe extern "C" fn(VkPhysicalDevice, *const VkDeviceCreateInfo, *const VkAllocationCallbacks, *mut VkDevice) -> VkResult, p_vkCreateFence: unsafe extern "C" fn(VkDevice, *const VkFenceCreateInfo, *const VkAllocationCallbacks, *mut VkFence) -> VkResult, p_vkCreateGraphicsPipelines: unsafe extern "C" fn(VkDevice, VkPipelineCache, u32, *const VkGraphicsPipelineCreateInfo, *const VkAllocationCallbacks, *mut VkPipeline) -> VkResult, p_vkCreateImage: unsafe extern "C" fn(VkDevice, *const VkImageCreateInfo, *const VkAllocationCallbacks, *mut VkImage) -> VkResult, p_vkCreateImageView: unsafe extern "C" fn(VkDevice, *const VkImageViewCreateInfo, *const VkAllocationCallbacks, *mut VkImageView) -> VkResult, p_vkCreateInstance: unsafe extern "C" fn(*const VkInstanceCreateInfo, *const VkAllocationCallbacks, *mut VkInstance) -> VkResult, p_vkCreatePipelineCache: unsafe extern "C" fn(VkDevice, *const VkPipelineCacheCreateInfo, *const VkAllocationCallbacks, *mut VkPipelineCache) -> VkResult, p_vkCreatePipelineLayout: unsafe extern "C" fn(VkDevice, *const VkPipelineLayoutCreateInfo, *const VkAllocationCallbacks, *mut VkPipelineLayout) -> VkResult, p_vkCreateQueryPool: unsafe extern "C" fn(VkDevice, *const VkQueryPoolCreateInfo, *const VkAllocationCallbacks, *mut VkQueryPool) -> VkResult, p_vkCreateSampler: unsafe extern "C" fn(VkDevice, *const VkSamplerCreateInfo, *const VkAllocationCallbacks, *mut VkSampler) -> VkResult, p_vkCreateSemaphore: unsafe extern "C" fn(VkDevice, *const VkSemaphoreCreateInfo, *const VkAllocationCallbacks, *mut VkSemaphore) -> VkResult, p_vkCreateShaderModule: unsafe extern "C" fn(VkDevice, *const VkShaderModuleCreateInfo, *const VkAllocationCallbacks, *mut VkShaderModule) -> VkResult, p_vkCreateSwapchainKHR: unsafe extern "C" fn(VkDevice, *const VkSwapchainCreateInfoKHR, *const VkAllocationCallbacks, *mut VkSwapchainKHR) -> VkResult, p_vkCreateVideoSessionKHR: unsafe extern "C" fn(VkDevice, *const VkVideoSessionCreateInfoKHR, *const VkAllocationCallbacks, *mut VkVideoSessionKHR) -> VkResult, p_vkCreateVideoSessionParametersKHR: unsafe extern "C" fn(VkDevice, *const VkVideoSessionParametersCreateInfoKHR, *const VkAllocationCallbacks, *mut VkVideoSessionParametersKHR) -> VkResult, p_vkDestroyBuffer: unsafe extern "C" fn(VkDevice, VkBuffer, *const VkAllocationCallbacks), p_vkDestroyCommandPool: unsafe extern "C" fn(VkDevice, VkCommandPool, *const VkAllocationCallbacks), p_vkDestroyDescriptorSetLayout: unsafe extern "C" fn(VkDevice, VkDescriptorSetLayout, *const VkAllocationCallbacks), p_vkDestroyDevice: unsafe extern "C" fn(VkDevice, *const VkAllocationCallbacks), p_vkDestroyFence: unsafe extern "C" fn(VkDevice, VkFence, *const VkAllocationCallbacks), p_vkDestroyImage: unsafe extern "C" fn(VkDevice, VkImage, *const VkAllocationCallbacks), p_vkDestroyImageView: unsafe extern "C" fn(VkDevice, VkImageView, *const VkAllocationCallbacks), p_vkDestroyInstance: unsafe extern "C" fn(VkInstance, *const VkAllocationCallbacks), p_vkDestroyPipeline: unsafe extern "C" fn(VkDevice, VkPipeline, *const VkAllocationCallbacks), p_vkDestroyPipelineCache: unsafe extern "C" fn(VkDevice, VkPipelineCache, *const VkAllocationCallbacks), p_vkDestroyPipelineLayout: unsafe extern "C" fn(VkDevice, VkPipelineLayout, *const VkAllocationCallbacks), p_vkDestroyQueryPool: unsafe extern "C" fn(VkDevice, VkQueryPool, *const VkAllocationCallbacks), p_vkDestroySampler: unsafe extern "C" fn(VkDevice, VkSampler, *const VkAllocationCallbacks), p_vkDestroySemaphore: unsafe extern "C" fn(VkDevice, VkSemaphore, *const VkAllocationCallbacks), p_vkDestroyShaderModule: unsafe extern "C" fn(VkDevice, VkShaderModule, *const VkAllocationCallbacks), p_vkDestroySurfaceKHR: unsafe extern "C" fn(VkInstance, VkSurfaceKHR, *const VkAllocationCallbacks), p_vkDestroySwapchainKHR: unsafe extern "C" fn(VkDevice, VkSwapchainKHR, *const VkAllocationCallbacks), p_vkDestroyVideoSessionKHR: unsafe extern "C" fn(VkDevice, VkVideoSessionKHR, *const VkAllocationCallbacks), p_vkDestroyVideoSessionParametersKHR: unsafe extern "C" fn(VkDevice, VkVideoSessionParametersKHR, *const VkAllocationCallbacks), p_vkDeviceWaitIdle: unsafe extern "C" fn(VkDevice) -> VkResult, p_vkEndCommandBuffer: unsafe extern "C" fn(VkCommandBuffer) -> VkResult, p_vkEnumerateDeviceExtensionProperties: unsafe extern "C" fn(VkPhysicalDevice, *const c_char, *mut u32, *mut VkExtensionProperties) -> VkResult, p_vkEnumerateInstanceExtensionProperties: unsafe extern "C" fn(*const c_char, *mut u32, *mut VkExtensionProperties) -> VkResult, p_vkEnumeratePhysicalDevices: unsafe extern "C" fn(VkInstance, *mut u32, *mut VkPhysicalDevice) -> VkResult, p_vkFreeMemory: unsafe extern "C" fn(VkDevice, VkDeviceMemory, *const VkAllocationCallbacks), p_vkGetBufferMemoryRequirements: unsafe extern "C" fn(VkDevice, VkBuffer, *mut VkMemoryRequirements), p_vkGetDeviceProcAddr: unsafe extern "C" fn(VkDevice, *const c_char) -> *const c_void, p_vkGetDeviceQueue: unsafe extern "C" fn(VkDevice, u32, u32, *mut VkQueue), p_vkGetFenceStatus: unsafe extern "C" fn(VkDevice, VkFence) -> VkResult, p_vkGetImageMemoryRequirements: unsafe extern "C" fn(VkDevice, VkImage, *mut VkMemoryRequirements), p_vkGetInstanceProcAddr: unsafe extern "C" fn(VkInstance, *const c_char) -> *const c_void, p_vkGetPhysicalDeviceFormatProperties: unsafe extern "C" fn(VkPhysicalDevice, VkFormat, *mut VkFormatProperties), p_vkGetPhysicalDeviceImageFormatProperties: unsafe extern "C" fn(VkPhysicalDevice, VkFormat, VkImageType, VkImageTiling, VkImageUsageFlags, VkImageCreateFlags, *mut VkImageFormatProperties) -> VkResult, p_vkGetPhysicalDeviceMemoryProperties: unsafe extern "C" fn(VkPhysicalDevice, *mut VkPhysicalDeviceMemoryProperties), p_vkGetPhysicalDeviceProperties: unsafe extern "C" fn(VkPhysicalDevice, *mut VkPhysicalDeviceProperties), p_vkGetPhysicalDeviceQueueFamilyProperties2: unsafe extern "C" fn(VkPhysicalDevice, *mut u32, *mut VkQueueFamilyProperties2), p_vkGetPhysicalDeviceSurfaceCapabilities2KHR: unsafe extern "C" fn(VkPhysicalDevice, *const VkPhysicalDeviceSurfaceInfo2KHR, *mut VkSurfaceCapabilities2KHR) -> VkResult, p_vkGetPhysicalDeviceSurfaceCapabilitiesKHR: unsafe extern "C" fn(VkPhysicalDevice, VkSurfaceKHR, *mut VkSurfaceCapabilitiesKHR) -> VkResult, p_vkGetPhysicalDeviceSurfaceFormatsKHR: unsafe extern "C" fn(VkPhysicalDevice, VkSurfaceKHR, *mut u32, *mut VkSurfaceFormatKHR) -> VkResult, p_vkGetPhysicalDeviceSurfacePresentModesKHR: unsafe extern "C" fn(VkPhysicalDevice, VkSurfaceKHR, *mut u32, *mut VkPresentModeKHR) -> VkResult, p_vkGetPhysicalDeviceSurfaceSupportKHR: unsafe extern "C" fn(VkPhysicalDevice, u32, VkSurfaceKHR, *mut VkBool32) -> VkResult, p_vkGetPhysicalDeviceVideoCapabilitiesKHR: unsafe extern "C" fn(VkPhysicalDevice, *const VkVideoProfileInfoKHR, *mut VkVideoCapabilitiesKHR) -> VkResult, p_vkGetPhysicalDeviceVideoFormatPropertiesKHR: unsafe extern "C" fn(VkPhysicalDevice, *const VkPhysicalDeviceVideoFormatInfoKHR, *mut u32, *mut VkVideoFormatPropertiesKHR) -> VkResult, p_vkGetPipelineCacheData: unsafe extern "C" fn(VkDevice, VkPipelineCache, *mut usize, *mut c_void) -> VkResult, p_vkGetQueryPoolResults: unsafe extern "C" fn(VkDevice, VkQueryPool, u32, u32, usize, *mut c_void, VkDeviceSize, VkQueryResultFlags) -> VkResult, p_vkGetSemaphoreCounterValue: unsafe extern "C" fn(VkDevice, VkSemaphore, *mut u64) -> VkResult, p_vkGetSwapchainImagesKHR: unsafe extern "C" fn(VkDevice, VkSwapchainKHR, *mut u32, *mut VkImage) -> VkResult, p_vkGetVideoSessionMemoryRequirementsKHR: unsafe extern "C" fn(VkDevice, VkVideoSessionKHR, *mut u32, *mut VkVideoSessionMemoryRequirementsKHR) -> VkResult, p_vkMapMemory: unsafe extern "C" fn(VkDevice, VkDeviceMemory, VkDeviceSize, VkDeviceSize, VkMemoryMapFlags, *mut *mut c_void) -> VkResult, p_vkQueuePresentKHR: unsafe extern "C" fn(VkQueue, *const VkPresentInfoKHR) -> VkResult, p_vkQueueSubmit2: unsafe extern "C" fn(VkQueue, u32, *const VkSubmitInfo2, VkFence) -> VkResult, p_vkQueueWaitIdle: unsafe extern "C" fn(VkQueue) -> VkResult, p_vkResetCommandBuffer: unsafe extern "C" fn(VkCommandBuffer, VkCommandBufferResetFlags) -> VkResult, p_vkResetCommandPool: unsafe extern "C" fn(VkDevice, VkCommandPool, VkCommandPoolResetFlags) -> VkResult, p_vkResetFences: unsafe extern "C" fn(VkDevice, u32, *const VkFence) -> VkResult, p_vkSetHdrMetadataEXT: unsafe extern "C" fn(VkDevice, u32, *const VkSwapchainKHR, *const VkHdrMetadataEXT), p_vkWaitForFences: unsafe extern "C" fn(VkDevice, u32, *const VkFence, VkBool32, u64) -> VkResult, p_vkWaitSemaphores: unsafe extern "C" fn(VkDevice, *const VkSemaphoreWaitInfo, u64) -> VkResult }
impl Api {
    pub fn load(get: &mut dyn FnMut(&std::ffi::CStr) -> *const c_void) -> Api { unsafe { Api { p_vkAcquireNextImageKHR: std::mem::transmute::<*const c_void, _>(get(c"vkAcquireNextImageKHR")), p_vkAllocateCommandBuffers: std::mem::transmute::<*const c_void, _>(get(c"vkAllocateCommandBuffers")), p_vkAllocateMemory: std::mem::transmute::<*const c_void, _>(get(c"vkAllocateMemory")), p_vkBeginCommandBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkBeginCommandBuffer")), p_vkBindBufferMemory: std::mem::transmute::<*const c_void, _>(get(c"vkBindBufferMemory")), p_vkBindImageMemory: std::mem::transmute::<*const c_void, _>(get(c"vkBindImageMemory")), p_vkBindVideoSessionMemoryKHR: std::mem::transmute::<*const c_void, _>(get(c"vkBindVideoSessionMemoryKHR")), p_vkCmdBeginRendering: std::mem::transmute::<*const c_void, _>(get(c"vkCmdBeginRendering")), p_vkCmdBeginVideoCodingKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCmdBeginVideoCodingKHR")), p_vkCmdBindIndexBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkCmdBindIndexBuffer")), p_vkCmdBindPipeline: std::mem::transmute::<*const c_void, _>(get(c"vkCmdBindPipeline")), p_vkCmdBindVertexBuffers: std::mem::transmute::<*const c_void, _>(get(c"vkCmdBindVertexBuffers")), p_vkCmdClearColorImage: std::mem::transmute::<*const c_void, _>(get(c"vkCmdClearColorImage")), p_vkCmdClearDepthStencilImage: std::mem::transmute::<*const c_void, _>(get(c"vkCmdClearDepthStencilImage")), p_vkCmdControlVideoCodingKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCmdControlVideoCodingKHR")), p_vkCmdCopyBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkCmdCopyBuffer")), p_vkCmdCopyBufferToImage: std::mem::transmute::<*const c_void, _>(get(c"vkCmdCopyBufferToImage")), p_vkCmdCopyImage: std::mem::transmute::<*const c_void, _>(get(c"vkCmdCopyImage")), p_vkCmdCopyImageToBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkCmdCopyImageToBuffer")), p_vkCmdDecodeVideoKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCmdDecodeVideoKHR")), p_vkCmdDispatch: std::mem::transmute::<*const c_void, _>(get(c"vkCmdDispatch")), p_vkCmdDraw: std::mem::transmute::<*const c_void, _>(get(c"vkCmdDraw")), p_vkCmdDrawIndexed: std::mem::transmute::<*const c_void, _>(get(c"vkCmdDrawIndexed")), p_vkCmdEndRendering: std::mem::transmute::<*const c_void, _>(get(c"vkCmdEndRendering")), p_vkCmdEndVideoCodingKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCmdEndVideoCodingKHR")), p_vkCmdPipelineBarrier2: std::mem::transmute::<*const c_void, _>(get(c"vkCmdPipelineBarrier2")), p_vkCmdPushConstants: std::mem::transmute::<*const c_void, _>(get(c"vkCmdPushConstants")), p_vkCmdPushDescriptorSetKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCmdPushDescriptorSetKHR")), p_vkCmdResetQueryPool: std::mem::transmute::<*const c_void, _>(get(c"vkCmdResetQueryPool")), p_vkCmdResolveImage: std::mem::transmute::<*const c_void, _>(get(c"vkCmdResolveImage")), p_vkCmdSetDepthCompareOp: std::mem::transmute::<*const c_void, _>(get(c"vkCmdSetDepthCompareOp")), p_vkCmdSetDepthWriteEnable: std::mem::transmute::<*const c_void, _>(get(c"vkCmdSetDepthWriteEnable")), p_vkCmdSetScissor: std::mem::transmute::<*const c_void, _>(get(c"vkCmdSetScissor")), p_vkCmdSetViewport: std::mem::transmute::<*const c_void, _>(get(c"vkCmdSetViewport")), p_vkCmdWriteTimestamp: std::mem::transmute::<*const c_void, _>(get(c"vkCmdWriteTimestamp")), p_vkCreateBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkCreateBuffer")), p_vkCreateCommandPool: std::mem::transmute::<*const c_void, _>(get(c"vkCreateCommandPool")), p_vkCreateComputePipelines: std::mem::transmute::<*const c_void, _>(get(c"vkCreateComputePipelines")), p_vkCreateDescriptorSetLayout: std::mem::transmute::<*const c_void, _>(get(c"vkCreateDescriptorSetLayout")), p_vkCreateDevice: std::mem::transmute::<*const c_void, _>(get(c"vkCreateDevice")), p_vkCreateFence: std::mem::transmute::<*const c_void, _>(get(c"vkCreateFence")), p_vkCreateGraphicsPipelines: std::mem::transmute::<*const c_void, _>(get(c"vkCreateGraphicsPipelines")), p_vkCreateImage: std::mem::transmute::<*const c_void, _>(get(c"vkCreateImage")), p_vkCreateImageView: std::mem::transmute::<*const c_void, _>(get(c"vkCreateImageView")), p_vkCreateInstance: std::mem::transmute::<*const c_void, _>(get(c"vkCreateInstance")), p_vkCreatePipelineCache: std::mem::transmute::<*const c_void, _>(get(c"vkCreatePipelineCache")), p_vkCreatePipelineLayout: std::mem::transmute::<*const c_void, _>(get(c"vkCreatePipelineLayout")), p_vkCreateQueryPool: std::mem::transmute::<*const c_void, _>(get(c"vkCreateQueryPool")), p_vkCreateSampler: std::mem::transmute::<*const c_void, _>(get(c"vkCreateSampler")), p_vkCreateSemaphore: std::mem::transmute::<*const c_void, _>(get(c"vkCreateSemaphore")), p_vkCreateShaderModule: std::mem::transmute::<*const c_void, _>(get(c"vkCreateShaderModule")), p_vkCreateSwapchainKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCreateSwapchainKHR")), p_vkCreateVideoSessionKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCreateVideoSessionKHR")), p_vkCreateVideoSessionParametersKHR: std::mem::transmute::<*const c_void, _>(get(c"vkCreateVideoSessionParametersKHR")), p_vkDestroyBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyBuffer")), p_vkDestroyCommandPool: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyCommandPool")), p_vkDestroyDescriptorSetLayout: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyDescriptorSetLayout")), p_vkDestroyDevice: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyDevice")), p_vkDestroyFence: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyFence")), p_vkDestroyImage: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyImage")), p_vkDestroyImageView: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyImageView")), p_vkDestroyInstance: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyInstance")), p_vkDestroyPipeline: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyPipeline")), p_vkDestroyPipelineCache: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyPipelineCache")), p_vkDestroyPipelineLayout: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyPipelineLayout")), p_vkDestroyQueryPool: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyQueryPool")), p_vkDestroySampler: std::mem::transmute::<*const c_void, _>(get(c"vkDestroySampler")), p_vkDestroySemaphore: std::mem::transmute::<*const c_void, _>(get(c"vkDestroySemaphore")), p_vkDestroyShaderModule: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyShaderModule")), p_vkDestroySurfaceKHR: std::mem::transmute::<*const c_void, _>(get(c"vkDestroySurfaceKHR")), p_vkDestroySwapchainKHR: std::mem::transmute::<*const c_void, _>(get(c"vkDestroySwapchainKHR")), p_vkDestroyVideoSessionKHR: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyVideoSessionKHR")), p_vkDestroyVideoSessionParametersKHR: std::mem::transmute::<*const c_void, _>(get(c"vkDestroyVideoSessionParametersKHR")), p_vkDeviceWaitIdle: std::mem::transmute::<*const c_void, _>(get(c"vkDeviceWaitIdle")), p_vkEndCommandBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkEndCommandBuffer")), p_vkEnumerateDeviceExtensionProperties: std::mem::transmute::<*const c_void, _>(get(c"vkEnumerateDeviceExtensionProperties")), p_vkEnumerateInstanceExtensionProperties: std::mem::transmute::<*const c_void, _>(get(c"vkEnumerateInstanceExtensionProperties")), p_vkEnumeratePhysicalDevices: std::mem::transmute::<*const c_void, _>(get(c"vkEnumeratePhysicalDevices")), p_vkFreeMemory: std::mem::transmute::<*const c_void, _>(get(c"vkFreeMemory")), p_vkGetBufferMemoryRequirements: std::mem::transmute::<*const c_void, _>(get(c"vkGetBufferMemoryRequirements")), p_vkGetDeviceProcAddr: std::mem::transmute::<*const c_void, _>(get(c"vkGetDeviceProcAddr")), p_vkGetDeviceQueue: std::mem::transmute::<*const c_void, _>(get(c"vkGetDeviceQueue")), p_vkGetFenceStatus: std::mem::transmute::<*const c_void, _>(get(c"vkGetFenceStatus")), p_vkGetImageMemoryRequirements: std::mem::transmute::<*const c_void, _>(get(c"vkGetImageMemoryRequirements")), p_vkGetInstanceProcAddr: std::mem::transmute::<*const c_void, _>(get(c"vkGetInstanceProcAddr")), p_vkGetPhysicalDeviceFormatProperties: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceFormatProperties")), p_vkGetPhysicalDeviceImageFormatProperties: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceImageFormatProperties")), p_vkGetPhysicalDeviceMemoryProperties: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceMemoryProperties")), p_vkGetPhysicalDeviceProperties: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceProperties")), p_vkGetPhysicalDeviceQueueFamilyProperties2: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceQueueFamilyProperties2")), p_vkGetPhysicalDeviceSurfaceCapabilities2KHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceSurfaceCapabilities2KHR")), p_vkGetPhysicalDeviceSurfaceCapabilitiesKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR")), p_vkGetPhysicalDeviceSurfaceFormatsKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceSurfaceFormatsKHR")), p_vkGetPhysicalDeviceSurfacePresentModesKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceSurfacePresentModesKHR")), p_vkGetPhysicalDeviceSurfaceSupportKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceSurfaceSupportKHR")), p_vkGetPhysicalDeviceVideoCapabilitiesKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceVideoCapabilitiesKHR")), p_vkGetPhysicalDeviceVideoFormatPropertiesKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetPhysicalDeviceVideoFormatPropertiesKHR")), p_vkGetPipelineCacheData: std::mem::transmute::<*const c_void, _>(get(c"vkGetPipelineCacheData")), p_vkGetQueryPoolResults: std::mem::transmute::<*const c_void, _>(get(c"vkGetQueryPoolResults")), p_vkGetSemaphoreCounterValue: std::mem::transmute::<*const c_void, _>(get(c"vkGetSemaphoreCounterValue")), p_vkGetSwapchainImagesKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetSwapchainImagesKHR")), p_vkGetVideoSessionMemoryRequirementsKHR: std::mem::transmute::<*const c_void, _>(get(c"vkGetVideoSessionMemoryRequirementsKHR")), p_vkMapMemory: std::mem::transmute::<*const c_void, _>(get(c"vkMapMemory")), p_vkQueuePresentKHR: std::mem::transmute::<*const c_void, _>(get(c"vkQueuePresentKHR")), p_vkQueueSubmit2: std::mem::transmute::<*const c_void, _>(get(c"vkQueueSubmit2")), p_vkQueueWaitIdle: std::mem::transmute::<*const c_void, _>(get(c"vkQueueWaitIdle")), p_vkResetCommandBuffer: std::mem::transmute::<*const c_void, _>(get(c"vkResetCommandBuffer")), p_vkResetCommandPool: std::mem::transmute::<*const c_void, _>(get(c"vkResetCommandPool")), p_vkResetFences: std::mem::transmute::<*const c_void, _>(get(c"vkResetFences")), p_vkSetHdrMetadataEXT: std::mem::transmute::<*const c_void, _>(get(c"vkSetHdrMetadataEXT")), p_vkWaitForFences: std::mem::transmute::<*const c_void, _>(get(c"vkWaitForFences")), p_vkWaitSemaphores: std::mem::transmute::<*const c_void, _>(get(c"vkWaitSemaphores")) } } }
    #[inline] pub fn vkAcquireNextImageKHR(&self, device: VkDevice, swapchain: VkSwapchainKHR, timeout: u64, semaphore: VkSemaphore, fence: VkFence, pImageIndex: *mut u32) -> VkResult { unsafe { (self.p_vkAcquireNextImageKHR)(device, swapchain, timeout, semaphore, fence, pImageIndex) } }
    #[inline] pub fn vkAllocateCommandBuffers(&self, device: VkDevice, pAllocateInfo: *const VkCommandBufferAllocateInfo, pCommandBuffers: *mut VkCommandBuffer) -> VkResult { unsafe { (self.p_vkAllocateCommandBuffers)(device, pAllocateInfo, pCommandBuffers) } }
    #[inline] pub fn vkAllocateMemory(&self, device: VkDevice, pAllocateInfo: *const VkMemoryAllocateInfo, pAllocator: *const VkAllocationCallbacks, pMemory: *mut VkDeviceMemory) -> VkResult { unsafe { (self.p_vkAllocateMemory)(device, pAllocateInfo, pAllocator, pMemory) } }
    #[inline] pub fn vkBeginCommandBuffer(&self, commandBuffer: VkCommandBuffer, pBeginInfo: *const VkCommandBufferBeginInfo) -> VkResult { unsafe { (self.p_vkBeginCommandBuffer)(commandBuffer, pBeginInfo) } }
    #[inline] pub fn vkBindBufferMemory(&self, device: VkDevice, buffer: VkBuffer, memory: VkDeviceMemory, memoryOffset: VkDeviceSize) -> VkResult { unsafe { (self.p_vkBindBufferMemory)(device, buffer, memory, memoryOffset) } }
    #[inline] pub fn vkBindImageMemory(&self, device: VkDevice, image: VkImage, memory: VkDeviceMemory, memoryOffset: VkDeviceSize) -> VkResult { unsafe { (self.p_vkBindImageMemory)(device, image, memory, memoryOffset) } }
    #[inline] pub fn vkBindVideoSessionMemoryKHR(&self, device: VkDevice, videoSession: VkVideoSessionKHR, bindSessionMemoryInfoCount: u32, pBindSessionMemoryInfos: *const VkBindVideoSessionMemoryInfoKHR) -> VkResult { unsafe { (self.p_vkBindVideoSessionMemoryKHR)(device, videoSession, bindSessionMemoryInfoCount, pBindSessionMemoryInfos) } }
    #[inline] pub fn vkCmdBeginRendering(&self, commandBuffer: VkCommandBuffer, pRenderingInfo: *const VkRenderingInfo) { unsafe { (self.p_vkCmdBeginRendering)(commandBuffer, pRenderingInfo) } }
    #[inline] pub fn vkCmdBeginVideoCodingKHR(&self, commandBuffer: VkCommandBuffer, pBeginInfo: *const VkVideoBeginCodingInfoKHR) { unsafe { (self.p_vkCmdBeginVideoCodingKHR)(commandBuffer, pBeginInfo) } }
    #[inline] pub fn vkCmdBindIndexBuffer(&self, commandBuffer: VkCommandBuffer, buffer: VkBuffer, offset: VkDeviceSize, indexType: VkIndexType) { unsafe { (self.p_vkCmdBindIndexBuffer)(commandBuffer, buffer, offset, indexType) } }
    #[inline] pub fn vkCmdBindPipeline(&self, commandBuffer: VkCommandBuffer, pipelineBindPoint: VkPipelineBindPoint, pipeline: VkPipeline) { unsafe { (self.p_vkCmdBindPipeline)(commandBuffer, pipelineBindPoint, pipeline) } }
    #[inline] pub fn vkCmdBindVertexBuffers(&self, commandBuffer: VkCommandBuffer, firstBinding: u32, bindingCount: u32, pBuffers: *const VkBuffer, pOffsets: *const VkDeviceSize) { unsafe { (self.p_vkCmdBindVertexBuffers)(commandBuffer, firstBinding, bindingCount, pBuffers, pOffsets) } }
    #[inline] pub fn vkCmdClearColorImage(&self, commandBuffer: VkCommandBuffer, image: VkImage, imageLayout: VkImageLayout, pColor: *const VkClearColorValue, rangeCount: u32, pRanges: *const VkImageSubresourceRange) { unsafe { (self.p_vkCmdClearColorImage)(commandBuffer, image, imageLayout, pColor, rangeCount, pRanges) } }
    #[inline] pub fn vkCmdClearDepthStencilImage(&self, commandBuffer: VkCommandBuffer, image: VkImage, imageLayout: VkImageLayout, pDepthStencil: *const VkClearDepthStencilValue, rangeCount: u32, pRanges: *const VkImageSubresourceRange) { unsafe { (self.p_vkCmdClearDepthStencilImage)(commandBuffer, image, imageLayout, pDepthStencil, rangeCount, pRanges) } }
    #[inline] pub fn vkCmdControlVideoCodingKHR(&self, commandBuffer: VkCommandBuffer, pCodingControlInfo: *const VkVideoCodingControlInfoKHR) { unsafe { (self.p_vkCmdControlVideoCodingKHR)(commandBuffer, pCodingControlInfo) } }
    #[inline] pub fn vkCmdCopyBuffer(&self, commandBuffer: VkCommandBuffer, srcBuffer: VkBuffer, dstBuffer: VkBuffer, regionCount: u32, pRegions: *const VkBufferCopy) { unsafe { (self.p_vkCmdCopyBuffer)(commandBuffer, srcBuffer, dstBuffer, regionCount, pRegions) } }
    #[inline] pub fn vkCmdCopyBufferToImage(&self, commandBuffer: VkCommandBuffer, srcBuffer: VkBuffer, dstImage: VkImage, dstImageLayout: VkImageLayout, regionCount: u32, pRegions: *const VkBufferImageCopy) { unsafe { (self.p_vkCmdCopyBufferToImage)(commandBuffer, srcBuffer, dstImage, dstImageLayout, regionCount, pRegions) } }
    #[inline] pub fn vkCmdCopyImage(&self, commandBuffer: VkCommandBuffer, srcImage: VkImage, srcImageLayout: VkImageLayout, dstImage: VkImage, dstImageLayout: VkImageLayout, regionCount: u32, pRegions: *const VkImageCopy) { unsafe { (self.p_vkCmdCopyImage)(commandBuffer, srcImage, srcImageLayout, dstImage, dstImageLayout, regionCount, pRegions) } }
    #[inline] pub fn vkCmdCopyImageToBuffer(&self, commandBuffer: VkCommandBuffer, srcImage: VkImage, srcImageLayout: VkImageLayout, dstBuffer: VkBuffer, regionCount: u32, pRegions: *const VkBufferImageCopy) { unsafe { (self.p_vkCmdCopyImageToBuffer)(commandBuffer, srcImage, srcImageLayout, dstBuffer, regionCount, pRegions) } }
    #[inline] pub fn vkCmdDecodeVideoKHR(&self, commandBuffer: VkCommandBuffer, pDecodeInfo: *const VkVideoDecodeInfoKHR) { unsafe { (self.p_vkCmdDecodeVideoKHR)(commandBuffer, pDecodeInfo) } }
    #[inline] pub fn vkCmdDispatch(&self, commandBuffer: VkCommandBuffer, groupCountX: u32, groupCountY: u32, groupCountZ: u32) { unsafe { (self.p_vkCmdDispatch)(commandBuffer, groupCountX, groupCountY, groupCountZ) } }
    #[inline] pub fn vkCmdDraw(&self, commandBuffer: VkCommandBuffer, vertexCount: u32, instanceCount: u32, firstVertex: u32, firstInstance: u32) { unsafe { (self.p_vkCmdDraw)(commandBuffer, vertexCount, instanceCount, firstVertex, firstInstance) } }
    #[inline] pub fn vkCmdDrawIndexed(&self, commandBuffer: VkCommandBuffer, indexCount: u32, instanceCount: u32, firstIndex: u32, vertexOffset: i32, firstInstance: u32) { unsafe { (self.p_vkCmdDrawIndexed)(commandBuffer, indexCount, instanceCount, firstIndex, vertexOffset, firstInstance) } }
    #[inline] pub fn vkCmdEndRendering(&self, commandBuffer: VkCommandBuffer) { unsafe { (self.p_vkCmdEndRendering)(commandBuffer) } }
    #[inline] pub fn vkCmdEndVideoCodingKHR(&self, commandBuffer: VkCommandBuffer, pEndCodingInfo: *const VkVideoEndCodingInfoKHR) { unsafe { (self.p_vkCmdEndVideoCodingKHR)(commandBuffer, pEndCodingInfo) } }
    #[inline] pub fn vkCmdPipelineBarrier2(&self, commandBuffer: VkCommandBuffer, pDependencyInfo: *const VkDependencyInfo) { unsafe { (self.p_vkCmdPipelineBarrier2)(commandBuffer, pDependencyInfo) } }
    #[inline] pub fn vkCmdPushConstants(&self, commandBuffer: VkCommandBuffer, layout: VkPipelineLayout, stageFlags: VkShaderStageFlags, offset: u32, size: u32, pValues: *const c_void) { unsafe { (self.p_vkCmdPushConstants)(commandBuffer, layout, stageFlags, offset, size, pValues) } }
    #[inline] pub fn vkCmdPushDescriptorSetKHR(&self, commandBuffer: VkCommandBuffer, pipelineBindPoint: VkPipelineBindPoint, layout: VkPipelineLayout, set: u32, descriptorWriteCount: u32, pDescriptorWrites: *const VkWriteDescriptorSet) { unsafe { (self.p_vkCmdPushDescriptorSetKHR)(commandBuffer, pipelineBindPoint, layout, set, descriptorWriteCount, pDescriptorWrites) } }
    #[inline] pub fn vkCmdResetQueryPool(&self, commandBuffer: VkCommandBuffer, queryPool: VkQueryPool, firstQuery: u32, queryCount: u32) { unsafe { (self.p_vkCmdResetQueryPool)(commandBuffer, queryPool, firstQuery, queryCount) } }
    #[inline] pub fn vkCmdResolveImage(&self, commandBuffer: VkCommandBuffer, srcImage: VkImage, srcImageLayout: VkImageLayout, dstImage: VkImage, dstImageLayout: VkImageLayout, regionCount: u32, pRegions: *const VkImageResolve) { unsafe { (self.p_vkCmdResolveImage)(commandBuffer, srcImage, srcImageLayout, dstImage, dstImageLayout, regionCount, pRegions) } }
    #[inline] pub fn vkCmdSetDepthCompareOp(&self, commandBuffer: VkCommandBuffer, depthCompareOp: VkCompareOp) { unsafe { (self.p_vkCmdSetDepthCompareOp)(commandBuffer, depthCompareOp) } }
    #[inline] pub fn vkCmdSetDepthWriteEnable(&self, commandBuffer: VkCommandBuffer, depthWriteEnable: VkBool32) { unsafe { (self.p_vkCmdSetDepthWriteEnable)(commandBuffer, depthWriteEnable) } }
    #[inline] pub fn vkCmdSetScissor(&self, commandBuffer: VkCommandBuffer, firstScissor: u32, scissorCount: u32, pScissors: *const VkRect2D) { unsafe { (self.p_vkCmdSetScissor)(commandBuffer, firstScissor, scissorCount, pScissors) } }
    #[inline] pub fn vkCmdSetViewport(&self, commandBuffer: VkCommandBuffer, firstViewport: u32, viewportCount: u32, pViewports: *const VkViewport) { unsafe { (self.p_vkCmdSetViewport)(commandBuffer, firstViewport, viewportCount, pViewports) } }
    #[inline] pub fn vkCmdWriteTimestamp(&self, commandBuffer: VkCommandBuffer, pipelineStage: VkPipelineStageFlagBits, queryPool: VkQueryPool, query: u32) { unsafe { (self.p_vkCmdWriteTimestamp)(commandBuffer, pipelineStage, queryPool, query) } }
    #[inline] pub fn vkCreateBuffer(&self, device: VkDevice, pCreateInfo: *const VkBufferCreateInfo, pAllocator: *const VkAllocationCallbacks, pBuffer: *mut VkBuffer) -> VkResult { unsafe { (self.p_vkCreateBuffer)(device, pCreateInfo, pAllocator, pBuffer) } }
    #[inline] pub fn vkCreateCommandPool(&self, device: VkDevice, pCreateInfo: *const VkCommandPoolCreateInfo, pAllocator: *const VkAllocationCallbacks, pCommandPool: *mut VkCommandPool) -> VkResult { unsafe { (self.p_vkCreateCommandPool)(device, pCreateInfo, pAllocator, pCommandPool) } }
    #[inline] pub fn vkCreateComputePipelines(&self, device: VkDevice, pipelineCache: VkPipelineCache, createInfoCount: u32, pCreateInfos: *const VkComputePipelineCreateInfo, pAllocator: *const VkAllocationCallbacks, pPipelines: *mut VkPipeline) -> VkResult { unsafe { (self.p_vkCreateComputePipelines)(device, pipelineCache, createInfoCount, pCreateInfos, pAllocator, pPipelines) } }
    #[inline] pub fn vkCreateDescriptorSetLayout(&self, device: VkDevice, pCreateInfo: *const VkDescriptorSetLayoutCreateInfo, pAllocator: *const VkAllocationCallbacks, pSetLayout: *mut VkDescriptorSetLayout) -> VkResult { unsafe { (self.p_vkCreateDescriptorSetLayout)(device, pCreateInfo, pAllocator, pSetLayout) } }
    #[inline] pub fn vkCreateDevice(&self, physicalDevice: VkPhysicalDevice, pCreateInfo: *const VkDeviceCreateInfo, pAllocator: *const VkAllocationCallbacks, pDevice: *mut VkDevice) -> VkResult { unsafe { (self.p_vkCreateDevice)(physicalDevice, pCreateInfo, pAllocator, pDevice) } }
    #[inline] pub fn vkCreateFence(&self, device: VkDevice, pCreateInfo: *const VkFenceCreateInfo, pAllocator: *const VkAllocationCallbacks, pFence: *mut VkFence) -> VkResult { unsafe { (self.p_vkCreateFence)(device, pCreateInfo, pAllocator, pFence) } }
    #[inline] pub fn vkCreateGraphicsPipelines(&self, device: VkDevice, pipelineCache: VkPipelineCache, createInfoCount: u32, pCreateInfos: *const VkGraphicsPipelineCreateInfo, pAllocator: *const VkAllocationCallbacks, pPipelines: *mut VkPipeline) -> VkResult { unsafe { (self.p_vkCreateGraphicsPipelines)(device, pipelineCache, createInfoCount, pCreateInfos, pAllocator, pPipelines) } }
    #[inline] pub fn vkCreateImage(&self, device: VkDevice, pCreateInfo: *const VkImageCreateInfo, pAllocator: *const VkAllocationCallbacks, pImage: *mut VkImage) -> VkResult { unsafe { (self.p_vkCreateImage)(device, pCreateInfo, pAllocator, pImage) } }
    #[inline] pub fn vkCreateImageView(&self, device: VkDevice, pCreateInfo: *const VkImageViewCreateInfo, pAllocator: *const VkAllocationCallbacks, pView: *mut VkImageView) -> VkResult { unsafe { (self.p_vkCreateImageView)(device, pCreateInfo, pAllocator, pView) } }
    #[inline] pub fn vkCreateInstance(&self, pCreateInfo: *const VkInstanceCreateInfo, pAllocator: *const VkAllocationCallbacks, pInstance: *mut VkInstance) -> VkResult { unsafe { (self.p_vkCreateInstance)(pCreateInfo, pAllocator, pInstance) } }
    #[inline] pub fn vkCreatePipelineCache(&self, device: VkDevice, pCreateInfo: *const VkPipelineCacheCreateInfo, pAllocator: *const VkAllocationCallbacks, pPipelineCache: *mut VkPipelineCache) -> VkResult { unsafe { (self.p_vkCreatePipelineCache)(device, pCreateInfo, pAllocator, pPipelineCache) } }
    #[inline] pub fn vkCreatePipelineLayout(&self, device: VkDevice, pCreateInfo: *const VkPipelineLayoutCreateInfo, pAllocator: *const VkAllocationCallbacks, pPipelineLayout: *mut VkPipelineLayout) -> VkResult { unsafe { (self.p_vkCreatePipelineLayout)(device, pCreateInfo, pAllocator, pPipelineLayout) } }
    #[inline] pub fn vkCreateQueryPool(&self, device: VkDevice, pCreateInfo: *const VkQueryPoolCreateInfo, pAllocator: *const VkAllocationCallbacks, pQueryPool: *mut VkQueryPool) -> VkResult { unsafe { (self.p_vkCreateQueryPool)(device, pCreateInfo, pAllocator, pQueryPool) } }
    #[inline] pub fn vkCreateSampler(&self, device: VkDevice, pCreateInfo: *const VkSamplerCreateInfo, pAllocator: *const VkAllocationCallbacks, pSampler: *mut VkSampler) -> VkResult { unsafe { (self.p_vkCreateSampler)(device, pCreateInfo, pAllocator, pSampler) } }
    #[inline] pub fn vkCreateSemaphore(&self, device: VkDevice, pCreateInfo: *const VkSemaphoreCreateInfo, pAllocator: *const VkAllocationCallbacks, pSemaphore: *mut VkSemaphore) -> VkResult { unsafe { (self.p_vkCreateSemaphore)(device, pCreateInfo, pAllocator, pSemaphore) } }
    #[inline] pub fn vkCreateShaderModule(&self, device: VkDevice, pCreateInfo: *const VkShaderModuleCreateInfo, pAllocator: *const VkAllocationCallbacks, pShaderModule: *mut VkShaderModule) -> VkResult { unsafe { (self.p_vkCreateShaderModule)(device, pCreateInfo, pAllocator, pShaderModule) } }
    #[inline] pub fn vkCreateSwapchainKHR(&self, device: VkDevice, pCreateInfo: *const VkSwapchainCreateInfoKHR, pAllocator: *const VkAllocationCallbacks, pSwapchain: *mut VkSwapchainKHR) -> VkResult { unsafe { (self.p_vkCreateSwapchainKHR)(device, pCreateInfo, pAllocator, pSwapchain) } }
    #[inline] pub fn vkCreateVideoSessionKHR(&self, device: VkDevice, pCreateInfo: *const VkVideoSessionCreateInfoKHR, pAllocator: *const VkAllocationCallbacks, pVideoSession: *mut VkVideoSessionKHR) -> VkResult { unsafe { (self.p_vkCreateVideoSessionKHR)(device, pCreateInfo, pAllocator, pVideoSession) } }
    #[inline] pub fn vkCreateVideoSessionParametersKHR(&self, device: VkDevice, pCreateInfo: *const VkVideoSessionParametersCreateInfoKHR, pAllocator: *const VkAllocationCallbacks, pVideoSessionParameters: *mut VkVideoSessionParametersKHR) -> VkResult { unsafe { (self.p_vkCreateVideoSessionParametersKHR)(device, pCreateInfo, pAllocator, pVideoSessionParameters) } }
    #[inline] pub fn vkDestroyBuffer(&self, device: VkDevice, buffer: VkBuffer, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyBuffer)(device, buffer, pAllocator) } }
    #[inline] pub fn vkDestroyCommandPool(&self, device: VkDevice, commandPool: VkCommandPool, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyCommandPool)(device, commandPool, pAllocator) } }
    #[inline] pub fn vkDestroyDescriptorSetLayout(&self, device: VkDevice, descriptorSetLayout: VkDescriptorSetLayout, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyDescriptorSetLayout)(device, descriptorSetLayout, pAllocator) } }
    #[inline] pub fn vkDestroyDevice(&self, device: VkDevice, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyDevice)(device, pAllocator) } }
    #[inline] pub fn vkDestroyFence(&self, device: VkDevice, fence: VkFence, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyFence)(device, fence, pAllocator) } }
    #[inline] pub fn vkDestroyImage(&self, device: VkDevice, image: VkImage, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyImage)(device, image, pAllocator) } }
    #[inline] pub fn vkDestroyImageView(&self, device: VkDevice, imageView: VkImageView, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyImageView)(device, imageView, pAllocator) } }
    #[inline] pub fn vkDestroyInstance(&self, instance: VkInstance, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyInstance)(instance, pAllocator) } }
    #[inline] pub fn vkDestroyPipeline(&self, device: VkDevice, pipeline: VkPipeline, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyPipeline)(device, pipeline, pAllocator) } }
    #[inline] pub fn vkDestroyPipelineCache(&self, device: VkDevice, pipelineCache: VkPipelineCache, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyPipelineCache)(device, pipelineCache, pAllocator) } }
    #[inline] pub fn vkDestroyPipelineLayout(&self, device: VkDevice, pipelineLayout: VkPipelineLayout, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyPipelineLayout)(device, pipelineLayout, pAllocator) } }
    #[inline] pub fn vkDestroyQueryPool(&self, device: VkDevice, queryPool: VkQueryPool, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyQueryPool)(device, queryPool, pAllocator) } }
    #[inline] pub fn vkDestroySampler(&self, device: VkDevice, sampler: VkSampler, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroySampler)(device, sampler, pAllocator) } }
    #[inline] pub fn vkDestroySemaphore(&self, device: VkDevice, semaphore: VkSemaphore, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroySemaphore)(device, semaphore, pAllocator) } }
    #[inline] pub fn vkDestroyShaderModule(&self, device: VkDevice, shaderModule: VkShaderModule, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyShaderModule)(device, shaderModule, pAllocator) } }
    #[inline] pub fn vkDestroySurfaceKHR(&self, instance: VkInstance, surface: VkSurfaceKHR, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroySurfaceKHR)(instance, surface, pAllocator) } }
    #[inline] pub fn vkDestroySwapchainKHR(&self, device: VkDevice, swapchain: VkSwapchainKHR, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroySwapchainKHR)(device, swapchain, pAllocator) } }
    #[inline] pub fn vkDestroyVideoSessionKHR(&self, device: VkDevice, videoSession: VkVideoSessionKHR, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyVideoSessionKHR)(device, videoSession, pAllocator) } }
    #[inline] pub fn vkDestroyVideoSessionParametersKHR(&self, device: VkDevice, videoSessionParameters: VkVideoSessionParametersKHR, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkDestroyVideoSessionParametersKHR)(device, videoSessionParameters, pAllocator) } }
    #[inline] pub fn vkDeviceWaitIdle(&self, device: VkDevice) -> VkResult { unsafe { (self.p_vkDeviceWaitIdle)(device) } }
    #[inline] pub fn vkEndCommandBuffer(&self, commandBuffer: VkCommandBuffer) -> VkResult { unsafe { (self.p_vkEndCommandBuffer)(commandBuffer) } }
    #[inline] pub fn vkEnumerateDeviceExtensionProperties(&self, physicalDevice: VkPhysicalDevice, pLayerName: *const c_char, pPropertyCount: *mut u32, pProperties: *mut VkExtensionProperties) -> VkResult { unsafe { (self.p_vkEnumerateDeviceExtensionProperties)(physicalDevice, pLayerName, pPropertyCount, pProperties) } }
    #[inline] pub fn vkEnumerateInstanceExtensionProperties(&self, pLayerName: *const c_char, pPropertyCount: *mut u32, pProperties: *mut VkExtensionProperties) -> VkResult { unsafe { (self.p_vkEnumerateInstanceExtensionProperties)(pLayerName, pPropertyCount, pProperties) } }
    #[inline] pub fn vkEnumeratePhysicalDevices(&self, instance: VkInstance, pPhysicalDeviceCount: *mut u32, pPhysicalDevices: *mut VkPhysicalDevice) -> VkResult { unsafe { (self.p_vkEnumeratePhysicalDevices)(instance, pPhysicalDeviceCount, pPhysicalDevices) } }
    #[inline] pub fn vkFreeMemory(&self, device: VkDevice, memory: VkDeviceMemory, pAllocator: *const VkAllocationCallbacks) { unsafe { (self.p_vkFreeMemory)(device, memory, pAllocator) } }
    #[inline] pub fn vkGetBufferMemoryRequirements(&self, device: VkDevice, buffer: VkBuffer, pMemoryRequirements: *mut VkMemoryRequirements) { unsafe { (self.p_vkGetBufferMemoryRequirements)(device, buffer, pMemoryRequirements) } }
    #[inline] pub fn vkGetDeviceProcAddr(&self, device: VkDevice, pName: *const c_char) -> *const c_void { unsafe { (self.p_vkGetDeviceProcAddr)(device, pName) } }
    #[inline] pub fn vkGetDeviceQueue(&self, device: VkDevice, queueFamilyIndex: u32, queueIndex: u32, pQueue: *mut VkQueue) { unsafe { (self.p_vkGetDeviceQueue)(device, queueFamilyIndex, queueIndex, pQueue) } }
    #[inline] pub fn vkGetFenceStatus(&self, device: VkDevice, fence: VkFence) -> VkResult { unsafe { (self.p_vkGetFenceStatus)(device, fence) } }
    #[inline] pub fn vkGetImageMemoryRequirements(&self, device: VkDevice, image: VkImage, pMemoryRequirements: *mut VkMemoryRequirements) { unsafe { (self.p_vkGetImageMemoryRequirements)(device, image, pMemoryRequirements) } }
    #[inline] pub fn vkGetInstanceProcAddr(&self, instance: VkInstance, pName: *const c_char) -> *const c_void { unsafe { (self.p_vkGetInstanceProcAddr)(instance, pName) } }
    #[inline] pub fn vkGetPhysicalDeviceFormatProperties(&self, physicalDevice: VkPhysicalDevice, format: VkFormat, pFormatProperties: *mut VkFormatProperties) { unsafe { (self.p_vkGetPhysicalDeviceFormatProperties)(physicalDevice, format, pFormatProperties) } }
    #[inline] pub fn vkGetPhysicalDeviceImageFormatProperties(&self, physicalDevice: VkPhysicalDevice, format: VkFormat, type_: VkImageType, tiling: VkImageTiling, usage: VkImageUsageFlags, flags: VkImageCreateFlags, pImageFormatProperties: *mut VkImageFormatProperties) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceImageFormatProperties)(physicalDevice, format, type_, tiling, usage, flags, pImageFormatProperties) } }
    #[inline] pub fn vkGetPhysicalDeviceMemoryProperties(&self, physicalDevice: VkPhysicalDevice, pMemoryProperties: *mut VkPhysicalDeviceMemoryProperties) { unsafe { (self.p_vkGetPhysicalDeviceMemoryProperties)(physicalDevice, pMemoryProperties) } }
    #[inline] pub fn vkGetPhysicalDeviceProperties(&self, physicalDevice: VkPhysicalDevice, pProperties: *mut VkPhysicalDeviceProperties) { unsafe { (self.p_vkGetPhysicalDeviceProperties)(physicalDevice, pProperties) } }
    #[inline] pub fn vkGetPhysicalDeviceQueueFamilyProperties2(&self, physicalDevice: VkPhysicalDevice, pQueueFamilyPropertyCount: *mut u32, pQueueFamilyProperties: *mut VkQueueFamilyProperties2) { unsafe { (self.p_vkGetPhysicalDeviceQueueFamilyProperties2)(physicalDevice, pQueueFamilyPropertyCount, pQueueFamilyProperties) } }
    #[inline] pub fn vkGetPhysicalDeviceSurfaceCapabilities2KHR(&self, physicalDevice: VkPhysicalDevice, pSurfaceInfo: *const VkPhysicalDeviceSurfaceInfo2KHR, pSurfaceCapabilities: *mut VkSurfaceCapabilities2KHR) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceSurfaceCapabilities2KHR)(physicalDevice, pSurfaceInfo, pSurfaceCapabilities) } }
    #[inline] pub fn vkGetPhysicalDeviceSurfaceCapabilitiesKHR(&self, physicalDevice: VkPhysicalDevice, surface: VkSurfaceKHR, pSurfaceCapabilities: *mut VkSurfaceCapabilitiesKHR) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceSurfaceCapabilitiesKHR)(physicalDevice, surface, pSurfaceCapabilities) } }
    #[inline] pub fn vkGetPhysicalDeviceSurfaceFormatsKHR(&self, physicalDevice: VkPhysicalDevice, surface: VkSurfaceKHR, pSurfaceFormatCount: *mut u32, pSurfaceFormats: *mut VkSurfaceFormatKHR) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceSurfaceFormatsKHR)(physicalDevice, surface, pSurfaceFormatCount, pSurfaceFormats) } }
    #[inline] pub fn vkGetPhysicalDeviceSurfacePresentModesKHR(&self, physicalDevice: VkPhysicalDevice, surface: VkSurfaceKHR, pPresentModeCount: *mut u32, pPresentModes: *mut VkPresentModeKHR) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceSurfacePresentModesKHR)(physicalDevice, surface, pPresentModeCount, pPresentModes) } }
    #[inline] pub fn vkGetPhysicalDeviceSurfaceSupportKHR(&self, physicalDevice: VkPhysicalDevice, queueFamilyIndex: u32, surface: VkSurfaceKHR, pSupported: *mut VkBool32) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceSurfaceSupportKHR)(physicalDevice, queueFamilyIndex, surface, pSupported) } }
    #[inline] pub fn vkGetPhysicalDeviceVideoCapabilitiesKHR(&self, physicalDevice: VkPhysicalDevice, pVideoProfile: *const VkVideoProfileInfoKHR, pCapabilities: *mut VkVideoCapabilitiesKHR) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceVideoCapabilitiesKHR)(physicalDevice, pVideoProfile, pCapabilities) } }
    #[inline] pub fn vkGetPhysicalDeviceVideoFormatPropertiesKHR(&self, physicalDevice: VkPhysicalDevice, pVideoFormatInfo: *const VkPhysicalDeviceVideoFormatInfoKHR, pVideoFormatPropertyCount: *mut u32, pVideoFormatProperties: *mut VkVideoFormatPropertiesKHR) -> VkResult { unsafe { (self.p_vkGetPhysicalDeviceVideoFormatPropertiesKHR)(physicalDevice, pVideoFormatInfo, pVideoFormatPropertyCount, pVideoFormatProperties) } }
    #[inline] pub fn vkGetPipelineCacheData(&self, device: VkDevice, pipelineCache: VkPipelineCache, pDataSize: *mut usize, pData: *mut c_void) -> VkResult { unsafe { (self.p_vkGetPipelineCacheData)(device, pipelineCache, pDataSize, pData) } }
    #[inline] pub fn vkGetQueryPoolResults(&self, device: VkDevice, queryPool: VkQueryPool, firstQuery: u32, queryCount: u32, dataSize: usize, pData: *mut c_void, stride: VkDeviceSize, flags: VkQueryResultFlags) -> VkResult { unsafe { (self.p_vkGetQueryPoolResults)(device, queryPool, firstQuery, queryCount, dataSize, pData, stride, flags) } }
    #[inline] pub fn vkGetSemaphoreCounterValue(&self, device: VkDevice, semaphore: VkSemaphore, pValue: *mut u64) -> VkResult { unsafe { (self.p_vkGetSemaphoreCounterValue)(device, semaphore, pValue) } }
    #[inline] pub fn vkGetSwapchainImagesKHR(&self, device: VkDevice, swapchain: VkSwapchainKHR, pSwapchainImageCount: *mut u32, pSwapchainImages: *mut VkImage) -> VkResult { unsafe { (self.p_vkGetSwapchainImagesKHR)(device, swapchain, pSwapchainImageCount, pSwapchainImages) } }
    #[inline] pub fn vkGetVideoSessionMemoryRequirementsKHR(&self, device: VkDevice, videoSession: VkVideoSessionKHR, pMemoryRequirementsCount: *mut u32, pMemoryRequirements: *mut VkVideoSessionMemoryRequirementsKHR) -> VkResult { unsafe { (self.p_vkGetVideoSessionMemoryRequirementsKHR)(device, videoSession, pMemoryRequirementsCount, pMemoryRequirements) } }
    #[inline] pub fn vkMapMemory(&self, device: VkDevice, memory: VkDeviceMemory, offset: VkDeviceSize, size: VkDeviceSize, flags: VkMemoryMapFlags, ppData: *mut *mut c_void) -> VkResult { unsafe { (self.p_vkMapMemory)(device, memory, offset, size, flags, ppData) } }
    #[inline] pub fn vkQueuePresentKHR(&self, queue: VkQueue, pPresentInfo: *const VkPresentInfoKHR) -> VkResult { unsafe { (self.p_vkQueuePresentKHR)(queue, pPresentInfo) } }
    #[inline] pub fn vkQueueSubmit2(&self, queue: VkQueue, submitCount: u32, pSubmits: *const VkSubmitInfo2, fence: VkFence) -> VkResult { unsafe { (self.p_vkQueueSubmit2)(queue, submitCount, pSubmits, fence) } }
    #[inline] pub fn vkQueueWaitIdle(&self, queue: VkQueue) -> VkResult { unsafe { (self.p_vkQueueWaitIdle)(queue) } }
    #[inline] pub fn vkResetCommandBuffer(&self, commandBuffer: VkCommandBuffer, flags: VkCommandBufferResetFlags) -> VkResult { unsafe { (self.p_vkResetCommandBuffer)(commandBuffer, flags) } }
    #[inline] pub fn vkResetCommandPool(&self, device: VkDevice, commandPool: VkCommandPool, flags: VkCommandPoolResetFlags) -> VkResult { unsafe { (self.p_vkResetCommandPool)(device, commandPool, flags) } }
    #[inline] pub fn vkResetFences(&self, device: VkDevice, fenceCount: u32, pFences: *const VkFence) -> VkResult { unsafe { (self.p_vkResetFences)(device, fenceCount, pFences) } }
    #[inline] pub fn vkSetHdrMetadataEXT(&self, device: VkDevice, swapchainCount: u32, pSwapchains: *const VkSwapchainKHR, pMetadata: *const VkHdrMetadataEXT) { unsafe { (self.p_vkSetHdrMetadataEXT)(device, swapchainCount, pSwapchains, pMetadata) } }
    #[inline] pub fn vkWaitForFences(&self, device: VkDevice, fenceCount: u32, pFences: *const VkFence, waitAll: VkBool32, timeout: u64) -> VkResult { unsafe { (self.p_vkWaitForFences)(device, fenceCount, pFences, waitAll, timeout) } }
    #[inline] pub fn vkWaitSemaphores(&self, device: VkDevice, pWaitInfo: *const VkSemaphoreWaitInfo, timeout: u64) -> VkResult { unsafe { (self.p_vkWaitSemaphores)(device, pWaitInfo, timeout) } }
}
