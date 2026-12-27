//! Static definitions for the Animation and Features (tweaks) tabs, ported
//! from `SystemTweaksViewModel.cs`.

pub struct AnimDef {
    pub name: &'static str,
    pub key: &'static str,
    pub desc: &'static str,
    pub suggestion: &'static str,
    pub default: &'static str,
}

pub const ANIM_DEFS: [AnimDef; 3] = [
    AnimDef {
        name: "窗口动画缩放",
        key: "window_animation_scale",
        desc: "界面小弹窗出现的过渡动画",
        suggestion: "建议 1.5",
        default: "1",
    },
    AnimDef {
        name: "过渡动画缩放",
        key: "transition_animation_scale",
        desc: "界面切换（Activity 跳转）的过渡动画",
        suggestion: "建议 1.5",
        default: "1",
    },
    AnimDef {
        name: "动画程序时长缩放",
        key: "animator_duration_scale",
        desc: "应用内动画时长（时钟指针、涟漪等）",
        suggestion: "建议 1.5，关动画设 0",
        default: "1",
    },
];

/// Animation preset choices (label, value) shown in the dropdown.
pub const ANIM_CHOICES: [(&str, &str); 6] = [
    ("0（关闭）", "0"),
    ("0.5", "0.5"),
    ("1（系统默认）", "1"),
    ("1.5（推荐）", "1.5"),
    ("2", "2"),
    ("5（慢动作）", "5"),
];

pub struct IconDef {
    pub name: &'static str,
    /// Token in `secure/icon_blacklist`; empty = controlled by private keys only.
    pub token: &'static str,
    pub default_on: bool,
    /// Vendor private keys ("space", "key"); the first key is the state source.
    pub keys: &'static [(&'static str, &'static str)],
}

pub const ICON_DEFS: [IconDef; 9] = [
    IconDef { name: "NFC 图标", token: "nfc", default_on: true, keys: &[("global", "icon_nfc")] },
    IconDef { name: "定位图标", token: "location", default_on: true, keys: &[("global", "icon_location")] },
    IconDef { name: "省电模式图标", token: "powersavingmode", default_on: true, keys: &[("global", "icon_battery_saver")] },
    IconDef { name: "闹钟图标", token: "alarm_clock", default_on: true, keys: &[("global", "icon_alarm_clock")] },
    IconDef { name: "HD 高清通话", token: "volte", default_on: true, keys: &[("global", "icon_hd")] },
    IconDef {
        name: "电池百分比",
        token: "",
        default_on: false,
        keys: &[("system", "battery_percent_switch"), ("system", "battery_percent_switch_in")],
    },
    IconDef { name: "护眼模式图标", token: "eyes_protect", default_on: true, keys: &[("global", "icon_eyecare")] },
    IconDef {
        name: "网速指示器",
        token: "",
        default_on: true,
        keys: &[("system", "show_network_speed_enabled"), ("system", "show_network_speed")],
    },
    IconDef { name: "双卡信号图标", token: "", default_on: true, keys: &[("global", "icon_signal_2")] },
];

pub struct QuickDef {
    pub name: &'static str,
    pub key: &'static str,
    pub space: &'static str,
    pub desc: &'static str,
    pub default: &'static str,
    pub read_only: bool,
}

pub const QUICK_DEFS: [QuickDef; 5] = [
    QuickDef { name: "保持唤醒（充电时不息屏）", key: "stay_on_while_plugged_in", space: "global", desc: "充电时屏幕常亮，调试方便", default: "0", read_only: false },
    QuickDef { name: "显示触摸操作", key: "show_touches", space: "system", desc: "屏幕显示触摸轨迹圆点", default: "0", read_only: false },
    QuickDef { name: "指针位置", key: "pointer_location", space: "system", desc: "显示触摸坐标与轨迹", default: "0", read_only: false },
    QuickDef { name: "严格模式", key: "strict_mode", space: "global", desc: "主线程磁盘/网络操作闪红提示", default: "0", read_only: false },
    QuickDef { name: "USB 调试（安全设置）", key: "adb_enabled", space: "global", desc: "ADB 调试总开关（关闭后工具断连）", default: "1", read_only: true },
];
