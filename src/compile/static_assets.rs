use super::{
    AssetReference, CompiledAsset, SAGE_NS, has_content, hash_xml, invalid, memory_stream_hash,
    required,
};
use crate::hash::fast_hash;
use crate::manifest::AssetId;
use roxmltree::Node;
use std::io;
use std::path::Path;

mod ability_buttons;
mod achievements;
mod ai_build;
mod ai_command;
mod ai_heuristics;
mod ai_inheritance;
mod ai_personality;
mod ai_settings;
mod ai_strategic;
mod ai_targeting;
mod armor;
mod attribute_modifier;
mod audio;
mod audio_file;
mod audio_settings;
mod binary;
mod campaign;
mod campaign_overrides;
pub(super) mod conquer_cards;
mod credits;
mod damage_fx;
mod emotion;
mod eva;
mod experience_level;
mod fonts;
mod formation;
mod fx_list;
mod game_lod;
mod game_map;
pub(super) mod game_object;
mod game_script_list;
mod global_ui;
mod hotkeys;
mod invisibility_template;
mod joypad_buttons;
mod locomotor;
mod map_overrides;
pub(super) mod music;
pub(super) mod music_conditions;
mod object_creation;
mod order_display;
mod particle_system;
mod pipeline_test;
mod player_power_button;
mod player_template;
mod road;
mod stance_template;
mod stock_common;
mod stock_content;
mod stock_environment;
mod stock_settings;
pub(super) mod subsystem_settings;
mod surface_mappings;
mod system_settings;
pub(super) mod targeting_compare;
mod tokenized;
mod ui_media;
mod upgrade;
mod visual_settings;
mod w3d_animation;
mod w3d_mesh;
mod weapon;

type Marshal = fn(Node<'_, '_>, &Path) -> io::Result<Marshaled>;

fn encoder(type_name: &str) -> Option<(u32, u8, Marshal)> {
    let encoder: (u32, u8, Marshal) = match type_name {
        "AIBudgetStateDefinition" => (0x99ff_1736, 0, ai_budget),
        "PlayerTechRank" => (0x1227_1bce, 1, player_tech_rank),
        "CameraSettings" => (0xfdcc_69de, 2, global_ui::camera),
        "UIDecalDestinationMarker" => (0xf4c9_ffa2, 94, campaign_overrides::destination_marker),
        "DynamicsSettings" => (0x9c2b_0961, 95, campaign_overrides::dynamics_settings),
        "Credits" => (0x10d6_57ee, 3, credits::credits),
        "HealthBarTemplate" => (0xaa4f_0d82, 4, global_ui::health_bar_template),
        "MpGameRules" => (0x34d9_1648, 5, mp_game_rules),
        "Video" => (0x8433_efa6, 6, video),
        "StringHashTable" => (super::string_hash_stream::TYPE_HASH, 84, string_hash_table),
        "HealthBarSettings" => (0xf62c_9169, 7, global_ui::health_bar_settings),
        "UnitIntro" => (0x5708_06d2, 8, unit_intro),
        "UnitTypeIcon" => (0xf9e6_8b56, 52, global_ui::unit_type_icon),
        "ButtonSingleStateData" => (0xe15d_5b18, 62, global_ui::button_single_state),
        "UnitAbilityButtonTemplate" => (0xb087_4c15, 63, ability_buttons::compile),
        "ExperienceLevelTemplate" => (0x20d1_6b26, 64, experience_level::compile),
        "RadiusCursor" => (0xa0af_5530, 65, global_ui::radius_cursor),
        "PackedTextureImage" => (0xf8fc_ad30, 53, global_ui::packed_texture_image),
        "VideoEventList" => (0x96da_1c03, 9, video_events),
        "LogicCommandSet" => (0x8ae8_b68c, 11, logic_commands),
        "LogicCommand" => (0x5687_00a8, 49, logic_command),
        "W3DCollisionBox" => (0x6e26_f699, 12, w3d_collision_box),
        "W3DHierarchy" => (0xed94_de61, 13, w3d_hierarchy),
        "MultiplayerColor" => (0x131c_20a0, 14, multiplayer_color),
        "HotKeySlot" => (0x93e2_3672, 15, hotkeys::slot),
        "MappableKey" => (0x84b6_aec1, 16, hotkeys::mappable_key),
        "UIMouseTacticalMainCommandBarHotKeys" => (0x73e3_11a9, 17, hotkeys::tactical),
        "DefaultHotKeys" => (0x4949_5abd, 18, hotkeys::map),
        "DebugHotKeys" => (0x045a_4cec, 18, hotkeys::map),
        "GeneralHotKeySlots" => (0x2710_c7a0, 17, hotkeys::general),
        "AIPersonalityDefinition" => (0xcb3c_9d2b, 19, ai_personality::compile),
        "SkirmishOpeningMove" => (0x6ff5_d680, 28, map_overrides::skirmish_opening_move),
        "AIBuildStateDefinition" => (0xcaac_2e6e, 28, ai_build::compile),
        "AIStateDefinition" => (0x0300_0af5, 28, ai_strategic::state),
        "AIStrategicStateDefinition" => (0xd63d_e874, 29, ai_strategic::compile),
        "AIStrategicStateName" => (0x048c_e7a4, 30, ai_strategic::state_name),
        "AIData" => (0x4123_a1aa, 30, ai_settings::data),
        "AIMicroManagerData" => (0x52ff_0fd3, 31, ai_settings::micro),
        "AITargetingHeuristic" => (0x92a7_8f51, 32, ai_targeting::compile),
        "AttributeModifier" => (0xf901_fe9b, 51, attribute_modifier::compile),
        "ArmorTemplate" => (0x641a_d32e, 33, armor::compile),
        "UpgradeTemplate" => (0x4f8d_2969, 34, upgrade::compile),
        "EvaEvent" => (0x70a6_4bea, 67, eva::event),
        "EvaSettings" => (0xafad_556c, 68, eva::settings),
        "LocomotorTemplate" => (0xca32_f95d, 69, locomotor::locomotor_template),
        "BounceKickTerrainMapping" => (0x7dc1_f449, 70, locomotor::bounce_kick_terrain_mapping),
        "TerrainParticleMapping" => (0xa321_84fe, 71, surface_mappings::terrain_particles),
        "DynamicsContactTagMapping" => (0x358a_b09d, 72, surface_mappings::dynamics_contacts),
        "PlayerPowerButtonTemplate" => (0xa640_9dd2, 73, player_power_button::compile),
        "JoypadCommandBarTemplate" => (0x74c4_71d9, 75, stock_content::ui_display),
        "UIJoypadCommandBarControlGroups" => (0xe599_4135, 84, stock_content::ui_display),
        "UIJoypadCommandBarCoopCommunicator" => (0xa903_f1e2, 84, stock_content::ui_display),
        "UIJoypadCommandBarHomogenousGroup" => (0x84a0_bf03, 84, stock_content::ui_display),
        "UIJoypadCommandBarMixedGroup" => (0xed6b_4dfa, 84, stock_content::ui_display),
        "UIJoypadCommandBarPlayerPowers" => (0x687a_641f, 84, stock_content::ui_display),
        "UIJoypadCommandBarSingleUnit" => (0x6b91_0c6b, 84, stock_content::ui_display),
        "UIJoypadCommandBarStances" => (0x444e_408d, 84, stock_content::ui_display),
        "UIJoypadCommandBarTopMenu" => (0x157d_0484, 84, stock_content::ui_display),
        "JoypadCommandBarButtonTemplate" => (0x2913_cc3c, 74, joypad_buttons::compile),
        "StanceTemplate" => (0x4829_f362, 75, stance_template::compile),
        "GameScriptList" => (0xa268_995a, 76, game_script_list::compile),
        "Road" => (0x2bfd_2964, 77, road::compile),
        "RadarTerrainImage" => (0xfbb7_431e, 78, map_overrides::radar_terrain_image),
        "GameMap" => (0xf465_7c12, 78, game_map::compile),
        "AudioSettings" => (0xd86e_d334, 83, audio_settings::settings),
        "AnimationSoundSettings" => (0xbcf8_03d4, 83, audio_settings::animation),
        "GraphicsHardware" => (0x42aa_52a8, 82, game_lod::hardware),
        "GameLODPreset" => (0xd948_d68d, 83, game_lod::preset),
        "StaticGameLOD" => (0x4a93_fc61, 83, game_lod::static_lod),
        "DynamicGameLOD" => (0x692b_85b7, 83, game_lod::dynamic_lod),
        "AudioLOD" => (0x014c_bb53, 83, audio_settings::lod),
        "ShaderOverride" => (0x3d5b_1d16, 83, order_display::shader_override),
        "OrdersManagerSettings" => (0x80fc_f268, 84, order_display::orders),
        "ConnectionLineManager" => (0x6b72_136f, 84, order_display::connection),
        "BuildSystemSettings" => (0xf806_9076, 83, system_settings::build),
        "UnitAISettings" => (0xf170_6644, 84, system_settings::unit_ai),
        "AchievementEvent" => (0xaadb_bfb3, 83, achievements::event),
        "GameplayConditionData" => (0xbd5c_0d6e, 83, achievements::condition),
        "GameplayAchievementTriggerData" => (0x1c88_a92d, 84, achievements::trigger),
        "MapNameToAchievementEventMapping" => (0x404d_9e5d, 84, achievements::map_name),
        "AIPersonalityToAchievementEventMapping" => (0x8ec2_496a, 84, achievements::personality),
        "PathfindSettings" => (0x9cbc_f9f1, 83, system_settings::pathfind),
        "ResourceSettings" => (0x5cfb_bd27, 83, system_settings::resource),
        "InvisibilityManagerSettings" => (0x64a4_f893, 83, system_settings::invisibility),
        "InvisibilityTemplate" => (0x18fc_f369, 83, invisibility_template::compile),
        "NetworkSettings" => (0x7d07_7c96, 83, subsystem_settings::network),
        "SkirmishSettings" => (0xe35d_b55b, 84, subsystem_settings::skirmish),
        "BreezeInfo" => (0x3516_a119, 83, subsystem_settings::breeze),
        "ModelSettings" => (0x9536_391f, 83, subsystem_settings::model),
        "TerrainVisualSettings" => (0x4fad_3c13, 83, subsystem_settings::terrain),
        "LightingSettings" => (0x24bc_d59d, 84, visual_settings::lighting),
        "DamageFXSettings" => (0x7a57_612c, 84, visual_settings::damage),
        "DrawGroupInfo" => (0x466b_d19e, 83, visual_settings::draw_group),
        "AutoParticleSystemSettings" => (0x4a58_1767, 83, visual_settings::auto_particles),
        "FontDirectory" => (0xd799_3143, 83, fonts::directory),
        "FontTranslation" => (0x6c31_5185, 83, fonts::translation),
        "FontDefaultSetting" => (0x0bc9_66d0, 83, fonts::settings),
        "FontSubstitution" => (0xa63e_49f9, 83, fonts::substitution),
        "FormationAssistant" => (0x3f42_c35d, 84, formation::assistant),
        "FormationAssistantTemplate" => (0x0953_9ecb, 84, formation::template),
        "FormationAssistantUnitDefinition" => (0x63ae_b1a5, 84, formation::unit),
        "FormationSelectionTemplate" => (0x0531_8e41, 84, formation::selection),
        "MouseCursor" => (0x13ed_4b89, 83, ui_media::cursor),
        "BasicMouseCursors" => (0x5a79_6288, 84, ui_media::basic_cursors),
        "BootupDisplaySequence" => (0xc10d_bce4, 84, ui_media::bootup),
        "ImageSequence" => (0xa1fb_baf4, 84, ui_media::image_sequence),
        "GiftManagerSettings" => (0xc93f_a545, 83, system_settings::gift),
        "LocalBuildListMonitor" => (0xd544_a0d3, 83, system_settings::build_list_monitor),
        "TargetingDistanceCompare" => (0xc00c_41f3, 76, targeting_compare::distance),
        "TargetingCombatChainCompare" => (0xb613_8c0d, 76, targeting_compare::marker),
        "TargetingInTurretArcCompare" => (0x5c98_6fb1, 76, targeting_compare::marker),
        "TargetingCompareList" => (0x4d83_d996, 77, targeting_compare::list),
        "MusicScriptTrack" => (0xbbde_2f64, 79, music::script_track),
        "MusicPalette" => (0xd96f_c160, 80, music::palette),
        "W3DAnimation" => (0x5545_5fe8, 66, w3d_animation::compile),
        "W3DMesh" => (0xcd8a_089c, 35, w3d_mesh::compile),
        "W3DContainer" => (0x619d_a33f, 36, w3d_mesh::container),
        "AmbientStream" => (0x6d16_24fb, 37, audio::single_sound),
        "MP3AmbientStream" => (0x1f53_3dca, 63, audio::single_sound),
        "MP3MusicTrack" => (0x7f9f_abc5, 62, audio::single_sound),
        "MP3DialogEvent" => (0x7850_dbf8, 61, audio::single_sound),
        "AudioEvent" => (0x560c_2e45, 38, audio::single_sound),
        "AudioEventOverridable" => (0x8a26_7f59, 38, audio::single_sound),
        "MusicTrack" => (0x07c5_0662, 59, audio::single_sound),
        "DialogEvent" => (0xd21e_8bf8, 60, audio::single_sound),
        "AudioEventLimitGroup" => (0x9531_4dea, 61, audio::limit_group),
        "Multisound" => (0xf79c_5a89, 57, audio::multisound),
        "FXParticleSystemTemplate" => (0x575c_23ba, 58, particle_system::compile),
        "OnDemandTextureImage" => (0x13db_2fbc, 41, on_demand_image),
        "DamageFX" => (0x0b2e_b0ab, 42, damage_fx::compile),
        "EmotionTemplate" => (0x40da_32d1, 54, emotion::compile),
        "ObjectCreationList" => (0x2273_a9d1, 55, object_creation::compile),
        "Language" => (0xbfff_81d6, 83, stock_common::language),
        "HeaderTemplate" => (0x401f_f46b, 84, stock_content::ui_display),
        "UIFloatingTextDisplay" => (0x8700_db82, 84, stock_content::ui_display),
        "UISubtitleDisplay" => (0x434c_6a31, 84, stock_content::ui_display),
        "UIMessageDisplay" => (0xd6d6_efaa, 84, stock_content::ui_display),
        "UITimerDisplay" => (0x7c1a_f1f2, 84, stock_content::ui_display),
        "UIMouseTacticalCommandCommunicateWithAllies" => {
            (0x8ba2_6c02, 84, stock_content::ui_display)
        }
        "UIMouseTacticalCommandEnter" => (0x4364_6c6a, 84, stock_content::ui_display),
        "UIMouseTacticalCommandPlaceAIBeacon" => (0xf99b_6672, 84, stock_content::ui_display),
        "UIMouseTacticalCommandSelect" => (0xdbe5_398f, 84, stock_content::ui_display),
        "UIMouseTacticalCommandSell" => (0xab4c_591b, 84, stock_content::ui_display),
        "UIMouseTacticalBuildQueueTab" => (0x107a_d864, 84, stock_content::ui_display),
        "UIMouseTacticalBuildQueueTypeTab" => (0xfd80_a557, 84, stock_content::ui_display),
        "UIMouseTacticalQuickChatDisplay" => (0x34be_eb16, 84, stock_content::ui_display),
        "UIMouseTacticalGroupSelection" => (0x4b91_c129, 84, stock_content::ui_display),
        "UIMouseTacticalLookAt" => (0x63e9_948b, 84, stock_content::ui_display),
        "UIMouseTacticalMiscHotKeys" => (0xd346_b6af, 84, stock_content::ui_display),
        "UIMouseTacticalPlayerPowerHotKeys" => (0x8aa6_bad8, 84, stock_content::ui_display),
        "UIMouseTacticalRadarTelestrator" => (0xab66_5329, 84, stock_content::ui_display),
        "UIMouseTacticalTelestrator" => (0x36a0_014e, 84, stock_content::ui_display),
        "UIMouseTacticalSelectionDetailsButtonHotKeys" => {
            (0x46c4_afe8, 84, stock_content::ui_display)
        }
        "UICoopTinting" => (0x054f_5ace, 84, stock_content::ui_display),
        "UIMouseDragSelectionFeedback" => (0x20c1_0a91, 84, stock_content::ui_display),
        "UIMouseHUDElementHotKeyGate" => (0xcd31_1e8e, 84, stock_content::ui_display),
        "UIMouseTacticalPlayerTechStoreButton" => (0x51e4_4cef, 84, stock_content::ui_display),
        "UIMouseVoiceChat" => (0xb3ee_cc17, 84, stock_content::ui_display),
        "UIQuickChatMessage" => (0x2c49_8c12, 84, stock_content::ui_display),
        "UICommandButton" => (0xaa15_908e, 84, stock_content::ui_display),
        "UIMouseTacticalExitContainerButton" => (0xb0f7_71e4, 84, stock_content::ui_display),
        "UIMouseTacticalSetStanceButton" => (0xf2b7_a980, 84, stock_content::ui_display),
        "UIDecalCloud" => (0x1363_fa2b, 84, stock_content::ui_display),
        "UIDecalGrid" => (0x003e_27ff, 84, stock_content::ui_display),
        "UIWorldBuilderDecalGrid" => (0x5793_f574, 84, stock_content::ui_display),
        "UIRadarObjectsLayer" => (0x81ba_0472, 84, stock_content::ui_display),
        "UIJoypadCommandBarButtonBuild" => (0x440a_fd34, 84, stock_content::ui_display),
        "MiscAudio" => (0x5879_481d, 84, stock_content::misc_reference_settings),
        "MiscEvaEvents" => (0xb521_a78f, 84, stock_content::misc_reference_settings),
        "IntelDB" => (0x2cc4_1189, 84, stock_content::ui_display),
        "TerrainAssetCollection" => (0x143c_c65f, 84, stock_content::ui_display),
        "ArmyDefinition" => (0x0cb4_7a77, 84, stock_content::ui_display),
        "TestTextureCollection" => (0xabd9_65d2, 84, pipeline_test::texture_collection),
        "TestGameObject" => (0x9608_e01c, 84, pipeline_test::game_object),
        "LargeGroupAudioMap" => (0x3e50_2246, 84, stock_content::ui_display),
        "CrowdResponse" => (0x07bc_a38c, 84, stock_content::ui_display),
        "MissionHotSpotSettings" => (0xfed7_6cc8, 84, stock_content::ui_display),
        "ScorchMarkSettings" => (0x698d_0dfa, 84, stock_content::ui_display),
        "W3DDeviceSettings" => (0x9d49_fcee, 84, stock_content::ui_display),
        "SiegeEvaEvent" => (0x1082_f8ac, 84, stock_content::ui_display),
        "PlayerTechUpgradeBinding" => (0xc402_5520, 84, stock_content::ui_display),
        "UIMilitaryCaptionDisplay" => (0x2e7c_50c8, 84, stock_content::ui_display),
        "AssetReportTable" => (0x6a9e_6e8b, 84, stock_settings::asset_report),
        "DLContent" => (0x629b_d41c, 84, stock_settings::downloadable_content),
        "WaterTextureList" => (0x7194_a098, 84, stock_settings::water_textures),
        "MeshInstanceTemplate" => (0x7538_2abd, 83, stock_settings::mesh),
        "Mouse" => (0x4a53_5d4b, 83, stock_settings::mouse),
        "MultiplayerSettings" => (0x9c2b_6e7e, 83, stock_settings::multiplayer),
        "UnitOverlayIconSettings" => (0xe812_807f, 84, stock_settings::unit_overlay),
        "RedAlertTemplate" => (0x07f5_b4d2, 84, stock_settings::red_alert),
        "Environment" => (0x4c11_a8fe, 91, stock_environment::environment),
        "ShadowMap" => (0x35df_b9f9, 88, stock_environment::shadow_map),
        "WaterTransparency" => (0x1f59_09eb, 90, stock_environment::water_transparency),
        "WaterSetting" => (0x1bfa_d724, 89, stock_environment::water_setting),
        "Weather" => (0xe23e_b9d9, 92, stock_environment::weather),
        "UIConfigList" => (0xe599_789d, 93, stock_content::ui_config_list),
        "EngagingContent" => (0x2b3b_15e0, 85, stock_content::engaging_content),
        "EngagingContentGroup" => (0x59e0_ac87, 86, stock_content::engaging_group),
        "EngagingContentSequence" => (0x0d81_f33d, 87, stock_content::engaging_sequence),
        "TutorialMapData" => (0x9585_118a, 83, stock_content::tutorial_map_data),
        "OnlineChatColors" => (0x522e_06c9, 83, stock_common::online_chat_colors),
        "ProjectilePath" => (0x38ee_1c79, 83, stock_common::projectile_path),
        "RegisteredObjectSet" => (0x0e02_4000, 83, stock_common::registered_object_set),
        "TheVersion" => (0xa5df_846f, 83, stock_common::version),
        "ObjectFilterAsset" => (0x4352_195e, 43, game_object::object_filter_asset),
        "PlayerTemplate" => (0x3521_4948, 50, player_template::compile),
        "PlayerTech" => (0x35dd_9987, 44, player_tech),
        "PurchasePlayerTechButtonTemplate" => {
            (0xb2c1_9d3c, 44, global_ui::purchase_player_tech_button)
        }
        "PlayerTechStoreTemplate" => (0x3a84_e115, 45, player_tech_store),
        "SpecialPowerTemplate" => (0x3aab_481c, 46, game_object::special_power::compile),
        "WeaponTemplate" => (0x0ce6_168e, 48, weapon::compile),
        "ConquerCardDefinitionUnit" => (0xda31_6c85, 87, conquer_cards::definition),
        "ConquerCardDefinitionStructure" => (0xca29_96f8, 87, conquer_cards::definition),
        "ConquerCardDefinitionPower" => (0x22ff_8476, 87, conquer_cards::definition),
        "ConquerCardPrebuiltDeck" => (0x3032_92a7, 88, conquer_cards::deck),
        "ForceFeedbackEvent" => (0xe1fe_71e8, 55, joypad_buttons::force_feedback),
        "FXList" => (0x9b13_1e26, 56, fx_list::compile),
        "GameObject" => (0xcb8d_0980, 10, game_object::compile),
        "PathMusicGameDynamicState" => (0xe2e2_4da7, 80, music::dynamic_state),
        "PathMusicGameDynamicStateSet" => (0x511d_9d37, 81, music::dynamic_state_set),
        "PathMusicGameDynamicTransition" => (0x82f0_728e, 79, music::dynamic_transition),
        "PathMusicEventSet" => (0x6209_4424, 23, music::event_set),
        "MapMetaData" => (0x481d_a8e6, 24, campaign::map_metadata),
        "MissionTemplate" => (0xd299_ec3a, 25, campaign::mission),
        "CampaignTemplate" => (0xd0c4_5a63, 26, campaign::campaign),
        "CampaignEnumerator" => (0x0714_c282, 27, campaign_enumerator),
        _ if let Some(type_hash) = stock_content::simple_button_type_hash(type_name) => {
            (type_hash, 84, stock_content::ui_display)
        }
        _ if let Some((type_hash, _)) = ui_media::tactical_cursor_layout(type_name) => {
            (type_hash, 84, ui_media::tactical_cursors)
        }
        _ => (
            music_conditions::type_hash(type_name)?,
            78,
            music_conditions::compile,
        ),
    };
    Some(encoder)
}

pub(super) fn has_encoder(type_name: &str) -> bool {
    encoder(type_name).is_some()
        || matches!(
            type_name,
            "AptAptData"
                | "AptConstData"
                | "AptDatData"
                | "AptGeometryData"
                | "PathMusicEvent"
                | "PathMusicMap"
                | "PathMusicTrack"
                | "AudioFile"
                | "AudioFileMP3Passthrough"
                | "OnDemandTexture"
                | "Texture"
                | "TerrainTextureAtlas"
                | "TestTexture"
        )
}

pub(super) fn compile_asset(
    node: Node<'_, '_>,
    path: &Path,
    source: &str,
) -> io::Result<CompiledAsset> {
    compile_asset_with_resolver(node, path, source, None, |value| {
        pipeline_test::resolve_local(path, value)
    })
}

// Some specialized encoders read plain decimal values. Resolve alternate SAGE
// spellings by schema type, never by field name or by guessing from a string.
fn marshal_xml(
    node: Node<'_, '_>,
    schema: Option<&game_object::Schema>,
    path: &Path,
) -> io::Result<Option<String>> {
    let source = node.document().input_text();
    let mut changes = Vec::new();
    if let Some(schema) = schema {
        schema.scalar_edits(node, path, &mut changes)?;
    }
    // EA reads the full scalar even with leading or embedded XML markup.
    // Preserve the original tree for hashing and Script's first-child verifier.
    let fragment = &source[node.range()];
    if fragment.contains("<!--") || fragment.contains("<?") {
        for parent in node.descendants().filter(Node::is_element) {
            if parent.first_element_child().is_some()
                || parent.has_tag_name((SAGE_NS, "Script"))
                || !parent.children().any(|n| n.is_comment() || n.is_pi())
                || !parent.children().any(|n| n.is_text())
            {
                continue;
            }
            // Re-escape the complete value: removing markup can create a
            // forbidden ]]> sequence. Preserve character references to CR.
            let mut joined = String::new();
            super::escape_xml(&scalar_text(parent), true, &mut joined);
            let range = parent.range();
            let start = parent.first_child().unwrap().range().start;
            let end = range.start + source[range].rfind("</").unwrap();
            changes.push((start..end, joined));
        }
    }
    if changes.is_empty() {
        return Ok(None);
    }
    changes.sort_unstable_by_key(|(range, _)| range.start);
    let mut xml = String::from("<AssetDeclaration");
    for ns in node.namespaces() {
        xml.push_str(" xmlns");
        if let Some(prefix) = ns.name() {
            xml.push(':');
            xml.push_str(prefix);
        }
        xml.push_str("=\"");
        super::escape_xml(ns.uri(), true, &mut xml);
        xml.push('"');
    }
    xml.push('>');
    let mut cursor = node.range().start;
    for (range, replacement) in changes {
        xml.push_str(&source[cursor..range.start]);
        xml.push_str(&replacement);
        cursor = range.end;
    }
    xml.push_str(&source[cursor..node.range().end]);
    xml.push_str("</AssetDeclaration>");
    Ok(Some(xml))
}

pub(super) fn compile_asset_with_resolver(
    node: Node<'_, '_>,
    path: &Path,
    source: &str,
    schema: Option<&game_object::Schema>,
    resolve: impl Fn(&str) -> io::Result<std::path::PathBuf>,
) -> io::Result<CompiledAsset> {
    let type_name = node.tag_name().name();
    let (id, asset_id) = declaration_id(node, path)?;
    if let Some(base) = node.attribute("inheritFrom") {
        return Err(invalid(
            path,
            format!("unsupported inheritance {type_name}:{id} from {base}"),
        ));
    }
    let (type_hash, sort_order, data, file_hashes) = if type_name == "TestTexture" {
        let (data, hashes) = pipeline_test::texture_with_resolver(node, path, resolve)?;
        (0x106b_a1eb, 84, data, hashes)
    } else {
        let (type_hash, sort_order, marshal) = encoder(type_name)
            .ok_or_else(|| invalid(path, format!("unsupported static asset type {type_name}")))?;
        // Preserve the original lexical spelling for EA's instance hash.
        let xml = marshal_xml(node, schema, path)?;
        let document = super::reparse_cleaned(xml.as_deref(), path)?;
        let input = document
            .as_ref()
            .and_then(|d| d.root_element().first_element_child())
            .unwrap_or(node);
        (type_hash, sort_order, marshal(input, path)?, Vec::new())
    };
    let processing_hash = if type_name == "W3DAnimation" {
        0xd650_5ce9
    } else if type_name == "W3DMesh" {
        // RA3's render plugin uses its compiler version XOR the runtime type hash.
        type_hash ^ 8
    } else if data.tokenized {
        type_hash + 0x1004
    } else {
        type_hash ^ 4
    };
    let mut instance_hash = hash_xml(node, processing_hash, path)?;
    if !file_hashes.is_empty() || !data.reference_types.is_empty() {
        instance_hash ^= memory_stream_hash(encode_words(
            file_hashes.into_iter().chain(data.reference_types),
        ));
    }
    Ok(CompiledAsset {
        id: asset_id,
        type_hash,
        instance_hash,
        name: format!("{type_name}:{id}"),
        source: source.to_owned(),
        payload: data.payload,
        relocations: encode_words(data.relocations),
        imports: encode_words(data.imports),
        references: data.references,
        weak_references: Vec::new(),
        custom_data: None,
        tokenized: data.tokenized,
        sort_order,
    })
}

pub(super) fn declaration_id<'a>(
    node: Node<'a, '_>,
    path: &Path,
) -> io::Result<(&'a str, AssetId)> {
    let type_name = node.tag_name().name();
    if node.tag_name().namespace() != Some(SAGE_NS) {
        return Err(invalid(
            path,
            format!("unsupported static asset type {type_name}"),
        ));
    }
    let id = required(node, "id", path)?;
    if id.contains(':') {
        return Err(invalid(path, "invalid asset ID"));
    }
    Ok((
        id,
        AssetId {
            type_id: fast_hash(type_name.as_bytes()),
            instance_id: hash_name(id),
        },
    ))
}

#[derive(Default)]
struct Marshaled {
    payload: Vec<u8>,
    relocations: Vec<u32>,
    imports: Vec<u32>,
    references: Vec<AssetReference>,
    reference_types: Vec<u32>,
    tokenized: bool,
}

pub(super) fn validate_attributes(
    node: Node<'_, '_>,
    allowed: &[&str],
    path: &Path,
) -> io::Result<()> {
    for attribute in node.attributes() {
        if attribute.namespace() == Some(super::XML_NS) && attribute.name() == "base" {
            continue;
        }
        if attribute.namespace().is_some() || !allowed.contains(&attribute.name()) {
            return Err(invalid(
                path,
                format!(
                    "unsupported {} attribute {}",
                    node.tag_name().name(),
                    attribute.name()
                ),
            ));
        }
    }
    Ok(())
}

fn string_hash_table(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id", "StringHashBin", "Version"], path)?;
    let (payload, relocations) = super::string_hash_stream::encode_declared_table(node, path)?;
    Ok(Marshaled {
        payload,
        relocations,
        ..Marshaled::default()
    })
}

fn video(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(
        node,
        &["id", "Filename", "Comment", "Volume", "SoundOverride"],
        path,
    )?;
    if has_content(node) {
        return Err(invalid(path, "unexpected content in Video"));
    }
    let filename = node
        .attribute("Filename")
        .ok_or_else(|| invalid(path, "missing Video Filename"))?;
    let comment = node.attribute("Comment").unwrap_or("No Comment");
    let volume = percentage(
        node.attribute("Volume").unwrap_or("80"),
        "Video volume",
        path,
    )?;
    let sound = match node.attribute("SoundOverride").unwrap_or("DUCK") {
        "DUCK" => 0,
        "NO_DUCK" => 1,
        _ => return Err(invalid(path, "invalid Video sound override")),
    };
    let mut data = binary::BinaryData {
        payload: vec![0; 28],
        relocations: Vec::new(),
        path,
    };
    data.string(4, filename)?;
    data.string(12, comment)?;
    data.word(20, volume.to_bits());
    data.word(24, sound);
    Ok(data.finish(Marshaled::default()))
}

fn ai_bank_account(value: &str, path: &Path) -> io::Result<u32> {
    match value {
        "INVESTMENT" => Ok(0),
        "SPECIAL_OPERATIONS" => Ok(1),
        "PRODUCTION" => Ok(2),
        "DEFENSE" => Ok(3),
        "TECHNOLOGY" => Ok(4),
        "SLUSH_FUND" => Ok(5),
        _ => Err(invalid(path, "invalid AI bank account")),
    }
}

fn ai_budget(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id"], path)?;
    let mut children = node.children().filter(Node::is_element);
    let heuristic = children
        .next()
        .filter(|node| node.has_tag_name((SAGE_NS, "Heuristic")))
        .ok_or_else(|| invalid(path, "expected AIBudgetStateDefinition/Heuristic"))?;
    let budget = children
        .next()
        .filter(|node| node.has_tag_name((SAGE_NS, "Budget")))
        .ok_or_else(|| invalid(path, "expected AIBudgetStateDefinition/Budget"))?;
    if children.next().is_some()
        || heuristic.attributes().len() != 0
        || budget.attributes().len() != 0
    {
        return Err(invalid(path, "invalid AIBudgetStateDefinition"));
    }

    let mut shares = Vec::new();
    for share in budget.children().filter(Node::is_element) {
        if !share.has_tag_name((SAGE_NS, "AccountShare")) || has_content(share) {
            return Err(invalid(path, "expected Budget/AccountShare"));
        }
        validate_attributes(share, &["Account", "Percent"], path)?;
        let account = ai_bank_account(share.attribute("Account").unwrap_or("INVESTMENT"), path)?;
        let percent = percentage(
            share.attribute("Percent").unwrap_or("0"),
            "AI bank account share",
            path,
        )?;
        shares.extend([account, percent.to_bits()]);
    }

    let mut binary = binary::BinaryData {
        payload: vec![0; 20],
        relocations: Vec::new(),
        path,
    };
    let first = binary.list(12, shares.len() / 2, 8)?;
    for (index, word) in shares.into_iter().enumerate() {
        binary.word(first + 4 * index, word);
    }
    let reference_types = ai_heuristics::write_heuristics(heuristic, 4, &mut binary)?;
    Ok(binary.finish(Marshaled {
        reference_types,
        ..Marshaled::default()
    }))
}

fn money_transaction_categories() -> &'static [String] {
    static CATEGORIES: std::sync::LazyLock<[Vec<String>; 1]> = std::sync::LazyLock::new(|| {
        schema_enums(
            include_str!("../../schemas/ra3/xsd/Includes/MoneyTransactionCategory.xsd"),
            ["MoneyTransactionCategory"],
        )
    });
    &CATEGORIES[0]
}

fn percentage(value: &str, field: &str, path: &Path) -> io::Result<f32> {
    let value = value.trim();
    Ok(finite_number(value.strip_suffix('%').unwrap_or(value), field, path)? * 0.01)
}

fn production_queue_type(value: &str, field: &str, path: &Path) -> io::Result<u32> {
    const QUEUES: &[&str] = &[
        "INVALID",
        "MAIN_STRUCTURE",
        "OTHER_STRUCTURE",
        "INFANTRY",
        "VEHICLE",
        "AIRCRAFT",
        "UPGRADE",
        "WATERCRAFT",
    ];
    QUEUES
        .iter()
        .position(|&queue| queue == value)
        .map(|index| (index as u32).wrapping_sub(1))
        .ok_or_else(|| invalid(path, format!("invalid {field} {value}")))
}

fn sage_bool(value: &str, name: &str, path: &Path) -> io::Result<u8> {
    match value.trim() {
        "true" | "True" | "1" => Ok(1),
        "false" | "False" | "0" => Ok(0),
        _ => Err(invalid(path, format!("invalid {name} {value:?}"))),
    }
}

// DurationTag takes a decimal millisecond prefix, unlike untagged client
// counters. EA multiplies in single precision before rounding up to frames.
fn duration_frames(value: &str) -> u32 {
    let value = value.trim_start();
    let bytes = value.as_bytes();
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let mut exponent = end + 1;
        if matches!(bytes.get(exponent), Some(b'+' | b'-')) {
            exponent += 1;
        }
        while bytes.get(exponent).is_some_and(u8::is_ascii_digit) {
            exponent += 1;
            end = exponent;
        }
    }
    let millis = value[..end].parse::<f32>().unwrap_or(0.0);
    (millis * 0.005).ceil() as i64 as u32
}

pub(super) fn sage_uint(value: &str, name: &str, path: &Path) -> io::Result<u32> {
    let value = value.trim();
    let number = if value == "0.0" {
        Ok(0)
    } else if let Some(hex) = value.strip_prefix("0x") {
        u64::from_str_radix(hex, 16)
    } else {
        value.parse::<u64>()
    };
    number
        .map(|value| value.min(u64::from(u32::MAX)) as u32)
        .map_err(|_| invalid(path, format!("invalid {name} {value:?}")))
}

fn sage_int(value: &str, name: &str, path: &Path) -> io::Result<u32> {
    let value = value.trim();
    let number = if let Some(hex) = value.strip_prefix("0x") {
        i64::from_str_radix(hex, 16)
    } else {
        value.parse::<i64>()
    };
    number
        .map(|value| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32 as u32)
        .map_err(|_| invalid(path, format!("invalid {name} {value:?}")))
}

fn finite_number(value: &str, field: &str, path: &Path) -> io::Result<f32> {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or_else(|| invalid(path, format!("invalid {field}")))
}

fn sage_angle(value: &str, field: &str, path: &Path) -> io::Result<f32> {
    let value = value.trim();
    if let Some(number) = value.strip_suffix('d') {
        Ok(finite_number(number, field, path)?.to_radians())
    } else if let Some(number) = value.strip_suffix('r') {
        finite_number(number, field, path)
    } else {
        Err(invalid(path, format!("invalid {field}")))
    }
}

fn sage_time(value: &str, field: &str, path: &Path) -> io::Result<f32> {
    if let Some(number) = value.trim().strip_suffix("ms") {
        return Ok(finite_number(number, field, path)? * 0.001);
    }
    let number = value
        .trim()
        .strip_suffix('s')
        .ok_or_else(|| invalid(path, format!("invalid {field}")))?;
    finite_number(number, field, path)
}

fn mp_game_rules(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    const TRANSFER: &str = "NumMinutesBeforePlayersCanTransferMoney";
    const CASH_FIELDS: [(&str, &str); 4] = [
        ("LoCash", "0"),
        ("HiCash", "0"),
        ("ChoiceStepAmount", "0"),
        ("DefaultChoiceIndex", "1"),
    ];
    validate_attributes(node, &["id", TRANSFER], path)?;
    let mut children = significant_children(node);
    let cash = required_element(&mut children, "SkirmishStartCash", path)?;
    validate_attributes(cash, &CASH_FIELDS.map(|(field, _)| field), path)?;
    if has_content(cash) || children.next().is_some() {
        return Err(invalid(path, "unexpected content in MpGameRules"));
    }
    let read = |node: Node<'_, '_>, field, default| {
        node.attribute(field)
            .unwrap_or(default)
            .trim()
            .parse::<i32>()
            .map(|value| value as u32)
            .map_err(|_| invalid(path, format!("invalid MpGameRules {field}")))
    };
    let mut words = [0; 6];
    words[1] = read(node, TRANSFER, "5")?;
    for (word, (field, default)) in words[2..].iter_mut().zip(CASH_FIELDS) {
        *word = read(cash, field, default)?;
    }
    Ok(Marshaled {
        payload: encode_words(words),
        ..Marshaled::default()
    })
}

fn w3d_collision_box(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id", "JoypadPickingOnly"], path)?;
    let mut children = significant_children(node);
    let mut words = [0; 8];
    for (name, offset) in [("Center", 1), ("Extent", 4)] {
        let vector = required_element(&mut children, name, path)?;
        validate_attributes(vector, &["X", "Y", "Z"], path)?;
        if has_content(vector) {
            return Err(invalid(path, format!("unexpected content in {name}")));
        }
        for (component, axis) in words[offset..offset + 3].iter_mut().zip(["X", "Y", "Z"]) {
            *component = finite_number(required(vector, axis, path)?, axis, path)?.to_bits();
        }
    }
    if children.next().is_some() {
        return Err(invalid(path, "unexpected content in W3DCollisionBox"));
    }
    words[7] = match node
        .attribute("JoypadPickingOnly")
        .unwrap_or("false")
        .trim()
    {
        "false" | "0" => 0,
        "true" | "1" => 1,
        _ => return Err(invalid(path, "invalid W3DCollisionBox JoypadPickingOnly")),
    };
    Ok(Marshaled {
        payload: encode_words(words),
        ..Marshaled::default()
    })
}

pub(super) fn significant_children<'a, 'input>(
    node: Node<'a, 'input>,
) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(|child| {
        child.is_element()
            || child.is_text() && child.text().is_some_and(|text| !text.trim().is_empty())
    })
}

fn required_element<'a, 'input>(
    children: &mut impl Iterator<Item = Node<'a, 'input>>,
    name: &str,
    path: &Path,
) -> io::Result<Node<'a, 'input>> {
    children
        .next()
        .filter(|child| child.has_tag_name((SAGE_NS, name)))
        .ok_or_else(|| invalid(path, format!("expected {name} element")))
}

fn w3d_hierarchy(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    const MATRIX: &[&str] = &[
        "M00", "M10", "M20", "M30", "M01", "M11", "M21", "M31", "M02", "M12", "M22", "M32", "M03",
        "M13", "M23", "M33",
    ];
    validate_attributes(node, &["id"], path)?;
    let count = u32::try_from(significant_children(node).count())
        .map_err(|_| invalid(path, "too many W3DHierarchy pivots"))?;
    if count == 0 {
        return Err(invalid(path, "W3DHierarchy requires a Pivot"));
    }
    let mut words = vec![0, count, 12];
    for pivot in significant_children(node) {
        if !pivot.has_tag_name((SAGE_NS, "Pivot")) {
            return Err(invalid(path, "unexpected element in W3DHierarchy"));
        }
        validate_attributes(pivot, &["Name", "Parent"], path)?;
        let name_hash = match pivot.attribute("Name") {
            None => 0,
            Some(name)
                if !name.is_empty() && name.bytes().all(|b| b == b' ' || b.is_ascii_graphic()) =>
            {
                hash_name(name)
            }
            Some(_) => return Err(invalid(path, "expected a nonempty ASCII Pivot Name")),
        };
        let parent = pivot
            .attribute("Parent")
            .unwrap_or("0")
            .trim()
            .parse::<i32>()
            .map_err(|_| invalid(path, "invalid W3DHierarchy Pivot Parent"))?;
        words.extend([name_hash, parent as u32]);
        let mut fields = significant_children(pivot);
        for (tag, attributes) in [
            ("Translation", &["X", "Y", "Z"][..]),
            ("Rotation", &["X", "Y", "Z", "W"][..]),
            ("FixupMatrix", MATRIX),
        ] {
            let field = required_element(&mut fields, tag, path)?;
            validate_attributes(field, attributes, path)?;
            if has_content(field) {
                return Err(invalid(path, format!("unexpected content in {tag}")));
            }
            for &attribute in attributes {
                let value = if tag == "FixupMatrix" {
                    field.attribute(attribute).unwrap_or("0")
                } else {
                    required(field, attribute, path)?
                };
                words.push(finite_number(value, attribute, path)?.to_bits());
            }
        }
        if fields.next().is_some() {
            return Err(invalid(path, "unexpected element in W3DHierarchy Pivot"));
        }
    }
    Ok(Marshaled {
        payload: encode_words(words),
        relocations: vec![8, u32::MAX],
        ..Marshaled::default()
    })
}

fn multiplayer_color(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id"], path)?;
    let mut children = significant_children(node).peekable();
    let rgb = color4(required_element(&mut children, "RGBColor", path)?, path)?;
    let tint = children
        .next_if(|child| child.has_tag_name((SAGE_NS, "RGBColorT")))
        .map(|child| color4(child, path))
        .transpose()?
        .unwrap_or(0);
    let night = color4(
        required_element(&mut children, "RGBNightColor", path)?,
        path,
    )?;
    let tooltip = required_element(&mut children, "TooltipName", path)?;
    let available = required_element(&mut children, "AvailableInMetaGame", path)?;
    if children.next().is_some() {
        return Err(invalid(path, "unexpected content in MultiplayerColor"));
    }
    let available = sage_bool(text_value(available, path)?, "AvailableInMetaGame", path)?;
    let mut data = binary::BinaryData {
        payload: encode_words([0, rgb, tint, night, 0, 0, u32::from(available)]),
        relocations: Vec::new(),
        path,
    };
    data.string(16, &string_element(tooltip, path)?)?;
    Ok(data.finish(Marshaled::default()))
}

// xs:string and AssetId require presence when declared required, but a
// present value can be empty. BinaryData::string applies EA's code page.
fn string_attribute<'a>(node: Node<'a, '_>, name: &str, path: &Path) -> io::Result<&'a str> {
    node.attribute(name)
        .ok_or_else(|| invalid(path, format!("missing {name} attribute")))
}

fn string_element<'a>(node: Node<'a, '_>, path: &Path) -> io::Result<std::borrow::Cow<'a, str>> {
    validate_attributes(node, &[], path)?;
    if node.first_element_child().is_some() {
        return Err(invalid(
            path,
            format!("unexpected {} child", node.tag_name().name()),
        ));
    }
    Ok(scalar_text(node))
}

fn color4(node: Node<'_, '_>, path: &Path) -> io::Result<u32> {
    color(node, &["B", "G", "R", "A"], 255, path)
}

fn color(node: Node<'_, '_>, channels: &[&str], alpha: u8, path: &Path) -> io::Result<u32> {
    validate_attributes(node, channels, path)?;
    if has_content(node) {
        return Err(invalid(path, "unexpected content in color"));
    }
    let mut bytes = [0, 0, 0, alpha];
    for (byte, &channel) in bytes.iter_mut().zip(channels) {
        let Some(value) = node.attribute(channel) else {
            continue;
        };
        *byte = value
            .trim()
            .parse()
            .map_err(|_| invalid(path, format!("invalid color channel {channel}")))?;
    }
    Ok(u32::from_le_bytes(bytes))
}

// XmlNode.InnerText joins text on both sides of inline comments. Hashes,
// validation and weak references must see the same value as the encoder.
fn scalar_text<'a>(node: Node<'a, '_>) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    if let Some(value) = super::element_default(node) {
        return Cow::Borrowed(value);
    }
    if node.first_element_child().is_some() {
        return Cow::Borrowed(node.text().unwrap_or_default());
    }
    let mut parts = node
        .children()
        .filter(Node::is_text)
        .filter_map(|n| n.text());
    let first = parts.next().unwrap_or_default();
    let Some(second) = parts.next() else {
        return Cow::Borrowed(first);
    };
    let mut joined = String::from(first);
    joined.push_str(second);
    joined.extend(parts);
    Cow::Owned(joined)
}

fn reference_text(node: Node<'_, '_>, path: &Path) -> io::Result<String> {
    if node.children().any(|child| child.is_element()) {
        return Err(invalid(
            path,
            format!("expected text in {}", node.tag_name().name()),
        ));
    }
    Ok(scalar_text(node).into_owned())
}

fn reference_value<'a>(node: Node<'a, '_>, path: &Path) -> io::Result<&'a str> {
    if node
        .children()
        .all(|child| child.is_comment() || child.is_pi())
    {
        validate_attributes(node, &[], path)?;
        return Ok("");
    }
    text_value(node, path)
}

fn text_value<'a>(node: Node<'a, '_>, path: &Path) -> io::Result<&'a str> {
    validate_attributes(node, &[], path)?;
    let mut children = significant_children(node);
    let value = children
        .next()
        .filter(Node::is_text)
        .and_then(|text| text.text())
        .filter(|value| value.is_ascii());
    match value {
        Some(value) if children.next().is_none() => Ok(value),
        _ => Err(invalid(
            path,
            format!("expected ASCII text in {}", node.tag_name().name()),
        )),
    }
}

fn on_demand_image(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id", "Texture", "Rotated"], path)?;
    let mut words = [0; 9];
    let mut result = Marshaled::default();
    if let Some(texture) = node
        .attribute("Texture")
        .filter(|value| !value.trim().is_empty())
    {
        let texture = texture.split_once('\\').map_or(texture, |(name, _)| name);
        let id = asset_reference(texture, "OnDemandTexture", path)?;
        result.references.push(id.into());
        result.reference_types.push(id.type_id);
        result.imports.extend([4, u32::MAX]);
        words[1] = 1;
    }
    words[8] = u32::from(fx_list::boolean(node, "Rotated", false, path)?);
    let mut children = significant_children(node);
    for (index, name) in ["Dimensions", "Coords", "TextureDimensions"]
        .into_iter()
        .enumerate()
    {
        let child = children
            .next()
            .filter(|child| child.has_tag_name((SAGE_NS, name)) && !has_content(*child))
            .ok_or_else(|| invalid(path, format!("expected {name}")))?;
        validate_attributes(child, &["x", "y"], path)?;
        for (axis, name) in ["x", "y"].into_iter().enumerate() {
            words[2 + index * 2 + axis] = child
                .attribute(name)
                .unwrap_or("0")
                .trim()
                .parse::<i32>()
                .map_err(|_| invalid(path, format!("invalid image coordinate {name}")))?
                as u32;
        }
    }
    if children.next().is_some() {
        return Err(invalid(path, "unexpected OnDemandTextureImage child"));
    }
    result.payload = encode_words(words);
    Ok(result)
}

fn unit_intro(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id", "Video", "Audio"], path)?;
    if has_content(node) {
        return Err(invalid(path, "unexpected content in UnitIntro"));
    }
    let video = asset_reference(required(node, "Video", path)?, "VideoEventList", path)?;
    let audio = node
        .attribute("Audio")
        .ok_or_else(|| invalid(path, "missing Audio attribute"))?;
    let mut result = Marshaled::default();
    let mut data = binary::BinaryData {
        payload: encode_words([0, video.instance_id, 0]),
        relocations: Vec::new(),
        path,
    };
    for attribute in node.attributes() {
        match attribute.name() {
            "Video" => result.reference_types.push(video.type_id),
            "Audio" => write_import(audio, "BaseAudioEventInfo", 8, &mut data, &mut result)?,
            _ => {}
        }
    }
    if !result.imports.is_empty() {
        result.imports.push(u32::MAX);
    }
    result.payload = data.payload;
    Ok(result)
}

fn video_events(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id"], path)?;
    let mut children = node.children().filter(Node::is_element);
    let events = children
        .next()
        .filter(|node| node.has_tag_name((SAGE_NS, "EventList")))
        .ok_or_else(|| invalid(path, "expected VideoEventList/EventList"))?;
    if children.next().is_some() || events.attributes().len() != 0 {
        return Err(invalid(path, "invalid VideoEventList"));
    }
    let events: Vec<_> = significant_children(events).collect();
    let mut data = binary::BinaryData {
        payload: vec![0; 12],
        relocations: Vec::new(),
        path,
    };
    let mut result = Marshaled::default();
    let table = data.list(4, events.len(), 4)?;
    // EA emits the pointers in each record before the pointers of its children.
    let mut child_relocations = Vec::new();
    for (index, event) in events.into_iter().enumerate() {
        let title = event.has_tag_name((SAGE_NS, "TitleCard"));
        if !title && !event.has_tag_name((SAGE_NS, "Movie")) {
            return Err(invalid(
                path,
                "expected Movie or TitleCard in VideoEventList",
            ));
        }
        let offset = data.allocate(table + index * 4, if title { 24 } else { 16 })?;
        let record = data.relocations.len();
        let mut children = significant_children(event).peekable();
        let fade_in = children.next_if(|n| n.has_tag_name((SAGE_NS, "FadeIn")));
        let fade_out = children.next_if(|n| n.has_tag_name((SAGE_NS, "FadeOut")));
        if title {
            data.word(offset, fast_hash(b"TitleCardEvent"));
            title_card(event, offset, &children.collect::<Vec<_>>(), &mut data)?;
        } else {
            validate_attributes(event, &["MovieAsset"], path)?;
            data.word(offset, fast_hash(b"MovieEvent"));
            if children.next().is_some() {
                return Err(invalid(path, "unexpected Movie fade data"));
            }
            write_import(
                required_reference(event, "MovieAsset", path)?,
                "Video",
                offset + 12,
                &mut data,
                &mut result,
            )?;
        }
        for (fade, pointer) in [(fade_in, offset + 4), (fade_out, offset + 8)] {
            if let Some(fade) = fade {
                video_fade(fade, pointer, &mut data)?;
            }
        }
        // TitleCard's own list and inherited fades precede TextInstance pointers,
        // which in turn precede the string lists allocated after the array.
        if title {
            let nested = &mut data.relocations[record + 1..];
            nested.sort_unstable();
        }
        child_relocations.extend(data.relocations.drain(record..));
    }
    data.relocations.extend(child_relocations);
    Ok(data.finish(result))
}

fn title_card(
    node: Node<'_, '_>,
    offset: usize,
    texts: &[Node<'_, '_>],
    data: &mut binary::BinaryData<'_>,
) -> io::Result<()> {
    let path = data.path;
    validate_attributes(node, &["DisplayTime"], path)?;
    let time = sage_time(required(node, "DisplayTime", path)?, "DisplayTime", path)?;
    data.word(offset + 12, time.to_bits());
    if texts.is_empty() {
        return Err(invalid(path, "TitleCard requires TextInstance"));
    }
    let start = data.list(offset + 16, texts.len(), 44)?;
    for (i, &text) in texts.iter().enumerate() {
        if !text.has_tag_name((SAGE_NS, "TextInstance")) {
            return Err(invalid(path, "expected TitleCard TextInstance"));
        }
        validate_attributes(
            text,
            &[
                "TextId",
                "Justification",
                "XOffset",
                "YOffset",
                "Font",
                "PointSize",
            ],
            path,
        )?;
        let base = start + i * 44;
        let ids = text
            .attribute("TextId")
            .ok_or_else(|| invalid(path, "missing TextId"))?;
        let ids = ids.split_ascii_whitespace();
        let list = data.list(base, ids.clone().count(), 8)?;
        for (index, id) in ids.enumerate() {
            data.string(list + index * 8, id)?;
        }
        let align = match text.attribute("Justification").unwrap_or("LEFT") {
            "LEFT" => 0,
            "RIGHT" => 1,
            "CENTER" => 2,
            _ => return Err(invalid(path, "invalid Justification")),
        };
        data.word(base + 8, align);
        for (field, pos) in [("XOffset", 12), ("YOffset", 16)] {
            data.word(
                base + pos,
                finite_number(text.attribute(field).unwrap_or("0"), field, path)?.to_bits(),
            );
        }
        data.string(
            base + 20,
            text.attribute("Font")
                .ok_or_else(|| invalid(path, "missing Font"))?,
        )?;
        data.word(
            base + 28,
            sage_int(required(text, "PointSize", path)?, "PointSize", path)?,
        );
        let mut children = significant_children(text);
        let color = children
            .next()
            .filter(|n| n.has_tag_name((SAGE_NS, "TextColor")))
            .ok_or_else(|| invalid(path, "missing TextColor"))?;
        if children.next().is_some() {
            return Err(invalid(path, "unexpected TextInstance content"));
        }
        video_color(color, base + 32, data)?;
    }
    Ok(())
}

fn video_color(
    color: Node<'_, '_>,
    start: usize,
    data: &mut binary::BinaryData<'_>,
) -> io::Result<()> {
    let path = data.path;
    fx_list::validate_leaf(color, &["r", "g", "b"], path)?;
    for (index, channel) in ["r", "g", "b"].into_iter().enumerate() {
        let value = finite_number(color.attribute(channel).unwrap_or("0"), channel, path)?;
        data.word(start + index * 4, value.to_bits());
    }
    Ok(())
}

fn video_fade(
    node: Node<'_, '_>,
    pointer: usize,
    data: &mut binary::BinaryData<'_>,
) -> io::Result<()> {
    let path = data.path;
    validate_attributes(node, &["FrameCount"], path)?;
    let frames = sage_int(required(node, "FrameCount", path)?, "FrameCount", path)?;
    let offset = data.allocate(pointer, 28)?;
    data.word(offset, frames);
    let mut colors = significant_children(node);
    for (name, start) in [("StartColor", offset + 4), ("EndColor", offset + 16)] {
        let color = colors
            .next()
            .filter(|color| color.has_tag_name((SAGE_NS, name)))
            .ok_or_else(|| invalid(path, format!("expected {name} in Movie fade")))?;
        video_color(color, start, data)?;
    }
    if colors.next().is_some() {
        return Err(invalid(path, "unexpected Movie fade color"));
    }
    Ok(())
}

fn player_tech_store(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id", "Faction"], path)?;
    let faction = global_ui::enum_value(
        required(node, "Faction", path)?,
        &["RANDOM", "Allies", "Soviet", "Japan", "Neutral"],
        path,
    )?
    .wrapping_sub(1);
    let rows: Vec<_> = significant_children(node).collect();
    if rows.len() != 5 {
        return Err(invalid(path, "expected five tech store rows"));
    }
    let mut data = binary::BinaryData {
        payload: vec![0; 16],
        relocations: Vec::new(),
        path,
    };
    let mut result = Marshaled::default();
    data.word(4, faction);
    let first = data.list(8, rows.len(), 8)?;
    for (index, row) in rows.into_iter().enumerate() {
        validate_attributes(row, &[], path)?;
        let buttons: Vec<_> = significant_children(row).collect();
        if !row.has_tag_name((SAGE_NS, "Row")) || buttons.len() != 3 {
            return Err(invalid(
                path,
                "expected three buttons in each tech store row",
            ));
        }
        let start = data.list(first + index * 8, buttons.len(), 4)?;
        for (index, button) in buttons.into_iter().enumerate() {
            if !button.has_tag_name((SAGE_NS, "Button")) {
                return Err(invalid(path, "expected tech store Button"));
            }
            write_import(
                reference_value(button, path)?,
                "PurchasePlayerTechButtonTemplate",
                start + index * 4,
                &mut data,
                &mut result,
            )?;
        }
    }
    Ok(data.finish(result))
}

fn player_tech(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id", "TechPointsRequired"], path)?;
    let points = sage_uint(
        node.attribute("TechPointsRequired").unwrap_or("0"),
        "TechPointsRequired",
        path,
    )?;
    reference_list(node, path, "TechDependency", "PlayerTech", vec![0, points])
}

fn player_tech_rank(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(
        node,
        &["id", "ExperiencePointsToNextRank", "TechPointsGranted"],
        path,
    )?;
    let value = |name| sage_uint(node.attribute(name).unwrap_or("0"), name, path);
    reference_list(
        node,
        path,
        "TechGranted",
        "PlayerTech",
        vec![
            0,
            value("ExperiencePointsToNextRank")?,
            value("TechPointsGranted")?,
        ],
    )
}

fn campaign_enumerator(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id"], path)?;
    if significant_children(node).next().is_none() {
        return Err(invalid(
            path,
            "CampaignEnumerator requires at least one Campaign",
        ));
    }
    reference_list(node, path, "Campaign", "CampaignTemplate", vec![0])
}

fn logic_command(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    use std::sync::OnceLock;
    static ENUMS: OnceLock<[Vec<String>; 2]> = OnceLock::new();
    let enums = ENUMS.get_or_init(|| {
        let schema = roxmltree::Document::parse(include_str!(
            "../../schemas/ra3/xsd/AssetTypeLogicCommand.xsd"
        ))
        .unwrap();
        ["LogicCommandType", "LogicCommandOptions"].map(|name| {
            schema
                .descendants()
                .find(|node| node.attribute("name") == Some(name))
                .unwrap()
                .descendants()
                .filter_map(|node| node.attribute("value").map(str::to_owned))
                .collect()
        })
    });
    validate_attributes(node, &["id", "Type", "Options"], path)?;
    let kind = node.attribute("Type").unwrap_or("NONE");
    let ordinal = enums[0]
        .iter()
        .position(|v| v == kind)
        .ok_or_else(|| invalid(path, "invalid LogicCommand Type"))?;
    let mut flags = 0;
    for option in node
        .attribute("Options")
        .unwrap_or("")
        .split_ascii_whitespace()
    {
        let bit = enums[1]
            .iter()
            .position(|v| v == option)
            .filter(|&i| i < 32)
            .ok_or_else(|| invalid(path, format!("invalid LogicCommand option {option}")))?;
        flags |= 1 << bit;
    }
    let mut data = binary::BinaryData {
        payload: vec![0; 28],
        relocations: Vec::new(),
        path,
    };
    data.word(4, ordinal as u32);
    data.word(8, flags);
    let mut result = Marshaled::default();
    let mut children = significant_children(node).peekable();
    for (name, ty, field) in [
        ("SpecialPower", "SpecialPowerTemplate", 12),
        ("Upgrade", "UpgradeTemplate", 16),
        ("Object", "GameObject", 20),
    ] {
        if let Some(child) = children.next_if(|child| child.has_tag_name((SAGE_NS, name))) {
            let value = reference_value(child, path)?;
            let offset = data.allocate(field, 4)?;
            write_import(value, ty, offset, &mut data, &mut result)?;
        }
    }
    if let Some(info) =
        children.next_if(|child| child.has_tag_name((SAGE_NS, "AISpecialPowerInfo")))
    {
        ai_command::write_info(info, &mut data, &mut result)?;
    }
    if let Some(child) = children.next() {
        return Err(invalid(
            path,
            format!("unsupported LogicCommand child {}", child.tag_name().name()),
        ));
    }
    if !data.relocations.is_empty() {
        data.relocations.sort_unstable();
        data.relocations.push(u32::MAX);
    }
    if !result.imports.is_empty() {
        result.imports.push(u32::MAX);
    }
    result.payload = data.payload;
    result.relocations = data.relocations;
    Ok(result)
}

fn logic_commands(node: Node<'_, '_>, path: &Path) -> io::Result<Marshaled> {
    validate_attributes(node, &["id"], path)?;
    reference_list(node, path, "Cmd", "LogicCommand", vec![0])
}

fn reference_list(
    node: Node<'_, '_>,
    path: &Path,
    element: &str,
    target_type: &str,
    mut words: Vec<u32>,
) -> io::Result<Marshaled> {
    let children: Vec<_> = significant_children(node).collect();
    let count_offset = words.len() * 4;
    words.extend([0, 0]);
    let mut data = binary::BinaryData {
        payload: encode_words(words),
        relocations: Vec::new(),
        path,
    };
    let mut result = Marshaled::default();
    let start = data.list(count_offset, children.len(), 4)?;
    for (index, child) in children.into_iter().enumerate() {
        if !child.has_tag_name((SAGE_NS, element)) {
            return Err(invalid(
                path,
                format!("expected a plain {element} reference"),
            ));
        }
        validate_attributes(child, &[], path)?;
        // Null slots count towards the array length but consume no import ordinal.
        write_import(
            &reference_text(child, path)?,
            target_type,
            start + index * 4,
            &mut data,
            &mut result,
        )?;
    }
    Ok(data.finish(result))
}

// A required reference must be present, but EA permits an explicit null slot.
fn required_reference<'a>(node: Node<'a, '_>, name: &str, path: &Path) -> io::Result<&'a str> {
    if node.attribute(name) == Some("") {
        return Ok("");
    }
    required(node, name, path)
}

fn weak_reference_id(
    value: &str,
    kind: &str,
    path: &Path,
    reference_types: &mut Vec<u32>,
) -> io::Result<u32> {
    if value.is_empty() {
        return Ok(0);
    }
    let id = asset_reference(value, kind, path)?;
    reference_types.push(id.type_id);
    Ok(id.instance_id)
}

fn write_import(
    value: &str,
    ty: &str,
    offset: usize,
    data: &mut binary::BinaryData<'_>,
    result: &mut Marshaled,
) -> io::Result<()> {
    if value.is_empty() {
        return Ok(());
    }
    let ordinal = if ty == "BaseAudioEventInfo" {
        game_object::audio_reference(
            value,
            data.path,
            &mut result.references,
            &mut result.reference_types,
        )?
    } else {
        let target = value.trim().split_once(':').map_or(ty, |(kind, _)| kind);
        let subtype = match ty {
            music_conditions::BASE => music_conditions::type_hash(target).is_some(),
            targeting_compare::BASE => targeting_compare::TYPES.contains(&target),
            conquer_cards::BASE => conquer_cards::TYPES.contains(&target),
            subsystem_settings::BASE => subsystem_settings::TYPES.contains(&target),
            _ => false,
        };
        let id = asset_reference(value, if subtype { target } else { ty }, data.path)?;
        result.reference_types.push(fast_hash(ty.as_bytes()));
        result.references.push(id.into());
        result.references.len() as u32
    };
    if ordinal == 0 {
        return Ok(());
    }
    data.word(offset, ordinal);
    result.imports.push(offset as u32);
    Ok(())
}

#[derive(Clone, Copy)]
struct ParsedReference<'a> {
    type_id: u32,
    instance_id: u32,
    kind: &'a str,
    name: &'a str,
}

impl ParsedReference<'_> {
    fn id(&self) -> AssetId {
        AssetId {
            type_id: self.type_id,
            instance_id: self.instance_id,
        }
    }

    fn with_external_type(self, kind: &str) -> AssetReference {
        AssetReference {
            id: self.id(),
            external_type: Some(fast_hash(kind.as_bytes())),
            name: Some(format!("{kind}:{}", self.name).into_boxed_str()),
        }
    }
}

impl From<ParsedReference<'_>> for AssetReference {
    fn from(reference: ParsedReference<'_>) -> Self {
        Self {
            id: reference.id(),
            external_type: None,
            name: Some(format!("{}:{}", reference.kind, reference.name).into_boxed_str()),
        }
    }
}

pub(super) fn inheritance_id(node: Node<'_, '_>, parent: &str, path: &Path) -> io::Result<AssetId> {
    Ok(asset_reference(parent, node.tag_name().name(), path)?.id())
}

fn asset_reference<'a>(
    value: &'a str,
    target_type: &'a str,
    path: &Path,
) -> io::Result<ParsedReference<'a>> {
    let value = value.trim();
    // Inherited XML can carry a reference ordinal appended by the schema materializer.
    let value = value.split_once('\\').map_or(value, |(name, _)| name);
    let (kind, name) = value.split_once(':').unwrap_or((target_type, value));
    let render_subtype = target_type == "BaseRenderAssetType"
        && matches!(kind, "W3DMesh" | "W3DContainer" | "W3DCollisionBox");
    if (kind != target_type && !render_subtype)
        || name.is_empty()
        || name.contains(':')
        || !name.is_ascii()
    {
        return Err(invalid(
            path,
            format!("invalid {target_type} reference {value:?}"),
        ));
    }
    Ok(ParsedReference {
        type_id: fast_hash(kind.as_bytes()),
        instance_id: hash_name(name),
        kind,
        name,
    })
}

fn audio_reference_parts<'a>(
    value: &'a str,
    target_type: &str,
    path: &Path,
) -> io::Result<Option<(&'a str, &'a str)>> {
    let (reference, ordinal) = value
        .split_once('\\')
        .map_or((value, None), |(name, ordinal)| (name, Some(ordinal)));
    if reference.trim().is_empty() {
        return Ok(None);
    }
    let (kind, name) = reference.split_once(':').unwrap_or(("", reference));
    if !kind
        .bytes()
        .chain(name.bytes())
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
        || ordinal.is_some_and(|ordinal| {
            ordinal.is_empty() || !ordinal.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return Err(invalid(
            path,
            format!("invalid {target_type} reference {reference:?}"),
        ));
    }
    Ok(Some((kind, name)))
}

fn parsed_audio_reference<'a>(kind: &'a str, name: &'a str) -> ParsedReference<'a> {
    ParsedReference {
        type_id: fast_hash(kind.as_bytes()),
        instance_id: if name.is_empty() { 0 } else { hash_name(name) },
        kind,
        name,
    }
}

#[derive(Default)]
struct AudioReferenceSchema {
    types: Vec<(String, &'static str)>,
    cache_key: u64,
}

thread_local! {
    static SDK_AUDIO_TYPES: std::cell::RefCell<AudioReferenceSchema> = const {
        std::cell::RefCell::new(AudioReferenceSchema { types: Vec::new(), cache_key: 0 })
    };
}

pub(super) struct SdkAudioTypes(AudioReferenceSchema);

impl SdkAudioTypes {
    pub(super) fn set(schema: &game_object::Schema) -> Self {
        use std::hash::{DefaultHasher, Hash, Hasher};

        let types = schema.audio_reference_types();
        let mut hasher = DefaultHasher::new();
        types.hash(&mut hasher);
        Self(SDK_AUDIO_TYPES.replace(AudioReferenceSchema {
            types,
            cache_key: hasher.finish(),
        }))
    }
}

impl Drop for SdkAudioTypes {
    fn drop(&mut self) {
        SDK_AUDIO_TYPES.replace(std::mem::take(&mut self.0));
    }
}

fn sdk_audio_subtype(kind: &str, target: &str) -> bool {
    SDK_AUDIO_TYPES.with_borrow(|schema| {
        schema
            .types
            .iter()
            .any(|(name, base)| name == kind && *base == target)
    })
}

pub(super) fn audio_schema_cache_key() -> u64 {
    SDK_AUDIO_TYPES.with_borrow(|schema| schema.cache_key)
}

// EA StringHash is case-sensitive in the payload. Unlike identifier hashes,
// empty strings yield zero and high tail bytes are signed.
fn string_hash_value(value: &str, field: &str, path: &Path) -> io::Result<u32> {
    let bytes = crate::compile::windows_1252(value)
        .ok_or_else(|| invalid(path, format!("{field} must use Windows-1252")))?;
    Ok(crate::hash::asset_string_hash(&bytes))
}

fn string_hash_attribute(node: Node<'_, '_>, field: &str, path: &Path) -> io::Result<u32> {
    string_hash_value(string_attribute(node, field, path)?, field, path)
}

fn poid_attribute(node: Node<'_, '_>, field: &str, path: &Path) -> io::Result<u32> {
    // AssetBase.xsd defines Poid as xs:string. Even a single space is significant.
    let value = string_attribute(node, field, path)?;
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/_.%@#$^() -?&\"<>+!".contains(&byte))
    {
        return Err(invalid(path, format!("invalid {field} Poid {value:?}")));
    }
    Ok(hash_name(value))
}

fn hash_name(name: &str) -> u32 {
    fast_hash(name.to_ascii_lowercase().as_bytes())
}

fn encode_words(words: impl IntoIterator<Item = u32>) -> Vec<u8> {
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn schema_enums<const N: usize>(schema: &'static str, names: [&str; N]) -> [Vec<String>; N] {
    let document = roxmltree::Document::parse(schema).expect("bundled schema must be valid");
    names.map(|name| {
        document
            .descendants()
            .find(|node| node.attribute("name") == Some(name))
            .expect("bundled enum must exist")
            .descendants()
            .filter_map(|node| node.attribute("value").map(str::to_owned))
            .collect()
    })
}
