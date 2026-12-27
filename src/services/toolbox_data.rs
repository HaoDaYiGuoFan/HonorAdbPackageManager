//! Static data for the Quick Toolbox tab (ported 1:1 from ToolboxViewModel.cs).

pub struct ToolboxEntry {
    pub name: &'static str,
    pub package: &'static str,
    pub safe_preset: bool,
    pub alternates: &'static [&'static str],
}

pub struct ToolboxCategory {
    pub name: &'static str,
    pub open: bool,
    /// RGB header color.
    pub color: (u8, u8, u8),
    pub items: &'static [ToolboxEntry],
}

const TEAL: (u8, u8, u8) = (0x1A, 0xAE, 0x9F);
const PURPLE: (u8, u8, u8) = (0x8C, 0x87, 0xC2);

macro_rules! item {
    ($name:expr, $pkg:expr) => {
        ToolboxEntry { name: $name, package: $pkg, safe_preset: false, alternates: &[] }
    };
    ($name:expr, $pkg:expr, safe) => {
        ToolboxEntry { name: $name, package: $pkg, safe_preset: true, alternates: &[] }
    };
    ($name:expr, $pkg:expr, safe, [$($alt:expr),* $(,)?]) => {
        ToolboxEntry { name: $name, package: $pkg, safe_preset: true, alternates: &[$($alt),*] }
    };
    ($name:expr, $pkg:expr, [$($alt:expr),* $(,)?]) => {
        ToolboxEntry { name: $name, package: $pkg, safe_preset: false, alternates: &[$($alt),*] }
    };
}

pub const CATEGORIES: &[ToolboxCategory] = &[
    ToolboxCategory {
        name: "荣耀全家桶",
        open: false,
        color: TEAL,
        items: &[
            item!("荣耀钱包", "com.hihonor.wallet", ["com.huawei.wallet"]),
            item!("荣耀视频", "com.hihonor.hnvideoplayer", ["com.huawei.himovie"]),
            item!("荣耀音乐", "com.hihonor.music", ["com.huawei.music"]),
            item!("荣耀阅读", "com.hihonor.hnreader", ["com.huawei.hwireader"]),
            item!("荣耀浏览器", "com.honor.browser", ["com.hihonor.browser"]),
            item!("荣耀智慧搜索", "com.hihonor.searchservice", ["com.huawei.search"]),
            item!("荣耀应用市场", "com.hihonor.appmarket", ["com.hihonor.market"]),
            item!("运动健康", "com.hihonor.health", ["com.huawei.health"]),
            item!("游戏中心", "com.hihonor.honorcool", ["com.huawei.gamebox"]),
            item!("荣耀商城", "com.hihonor.vmall"),
            item!("我的荣耀", "com.hihonor.memberservice"),
        ],
    },
    ToolboxCategory {
        name: "智慧增值服务",
        open: false,
        color: TEAL,
        items: &[
            item!("智慧搜索", "com.hihonor.search", ["com.huawei.hwsearch"]),
            item!("智慧助手", "com.hihonor.assistant", ["com.huawei.intelligent"]),
            item!("智慧识屏", "com.hihonor.pengine", ["com.huawei.hitouch"]),
            item!("YOYO 语音", "com.hihonor.vassistant", ["com.huawei.vassistant"]),
            item!("智慧视觉(扫一扫)", "com.hihonor.scanner", ["com.huawei.scanner"]),
            item!("负一屏", "com.hihonor.hiboard", ["com.huawei.recsys"]),
            item!("快应用中心", "com.hihonor.fastapp", ["com.huawei.fastapp"]),
            item!("服务卡片", "com.hihonor.sceneservice", ["com.huawei.hicard"]),
            item!("智慧推荐", "com.hihonor.recsys", ["com.huawei.recsys"]),
            item!("智慧建议", "com.hihonor.suggestion", ["com.huawei.suggestion"]),
        ],
    },
    ToolboxCategory {
        name: "系统功能",
        open: false,
        color: PURPLE,
        items: &[
            item!("主题", "com.hihonor.thememanager", ["com.huawei.android.thememanager"]),
            item!("天气", "com.hihonor.android.totemweather", ["com.huawei.android.totemweather"]),
            item!("畅连", "com.hihonor.hiskytone", ["com.huawei.hiskytone"]),
            item!("备份", "com.hihonor.kobackup", ["com.huawei.KoBackup"]),
            item!("彩信服务", "com.hihonor.mms.service", ["com.android.mms.service"]),
            item!("旅行助手", "com.hihonor.scenepack", ["com.huawei.scenepack"]),
            item!("花瓣剪辑", "com.hihonor.videoeditor"),
            item!("杂志锁屏", "com.hihonor.magazine", ["com.huawei.magazine"]),
            item!("系统更新", "com.hihonor.ouc", ["com.huawei.android.hwouc"]),
            item!("查找设备", "com.hihonor.findmydevice", ["com.hihonor.android.findmyphone", "com.huawei.android.findmyphone"]),
        ],
    },
    ToolboxCategory {
        name: "专项功能",
        open: false,
        color: PURPLE,
        items: &[
            item!("云空间", "com.hihonor.hncloud", ["com.hihonor.cloud", "com.huawei.hicloud"]),
            item!("天际通", "com.hihonor.hiskytone.data", ["com.huawei.skytone"]),
            item!("讯飞引擎", "com.hihonor.voiceengine"),
            item!("工程菜单", "com.hihonor.android.projectmenu", safe, ["com.android.huawei.projectmenu"]),
            item!("多屏协同", "com.hihonor.dmsdp", ["com.huawei.dmsdp"]),
            item!("紧急信息", "com.hihonor.emergency", ["com.android.emergency"]),
            item!("广告服务", "com.hihonor.adsservice", safe),
            item!("智慧推荐广告", "com.hihonor.intelligent", safe, ["com.huawei.intelligent"]),
        ],
    },
    ToolboxCategory {
        name: "冗余服务（可一键停用）",
        open: false,
        color: TEAL,
        items: &[
            item!("杂志锁屏订阅", "com.hihonor.magazine", safe, ["com.huawei.magazine"]),
            item!("广告服务", "com.hihonor.adsservice", safe),
            item!("智慧推荐", "com.hihonor.recsys", safe),
            item!("智慧建议", "com.hihonor.suggestion", safe),
            item!("智慧推荐引擎", "com.hihonor.pengine", safe),
            item!("用户体验分析", "com.hihonor.bd", safe, ["com.huawei.bd"]),
            item!("后台查杀", "com.hihonor.powergenie", safe, ["com.huawei.powergenie"]),
            item!("日志上报", "com.hihonor.android.chr", safe, ["com.huawei.android.chr"]),
            item!("问题反馈", "com.hihonor.feedback", safe),
            item!("使用技巧", "com.hihonor.tips", safe, ["com.huawei.android.tips"]),
            item!("玩机技巧推送", "com.hihonor.tipsowe", safe, ["com.huawei.tipsove"]),
            item!("快应用中心", "com.hihonor.fastapp", safe),
        ],
    },
];
