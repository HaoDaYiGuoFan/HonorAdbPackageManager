using System.Collections.ObjectModel;
using System.Windows.Media;

namespace HonorAdbPackageManager.Models;

/// <summary>主列表每一行的数据源（知识库匹配后的完整包信息）</summary>
public class PackageItem : INotifyPropertyChanged
{
    private ImageSource? _icon;
    private string _appLabel = string.Empty;
    private string _description = string.Empty;
    private PackageStatus _status = PackageStatus.Enabled;
    private RiskLevel _risk = RiskLevel.Low;
    private PackageType _type = PackageType.ThirdParty;
    private bool _canUninstall = true;
    private string _remark = string.Empty;

    public string PackageName { get; set; } = string.Empty;

    public string AppLabel
    {
        get => _appLabel;
        set { if (_appLabel != value) { _appLabel = value; Raise(nameof(AppLabel)); } }
    }

    /// <summary>图标（从 APK 提取；null 时显示首字母占位）</summary>
    public ImageSource? Icon
    {
        get => _icon;
        set { if (!ReferenceEquals(_icon, value)) { _icon = value; Raise(nameof(Icon)); } }
    }

    public PackageType PackageType
    {
        get => _type;
        set { if (_type != value) { _type = value; Raise(nameof(PackageType)); Raise(nameof(ActionButtonText)); } }
    }

    public RiskLevel UninstallRisk
    {
        get => _risk;
        set { if (_risk != value) { _risk = value; Raise(nameof(UninstallRisk)); } }
    }

    public PackageStatus Status
    {
        get => _status;
        set { if (_status != value) { _status = value; Raise(nameof(Status)); Raise(nameof(ActionButtonText)); } }
    }

    /// <summary>是否允许 卸载/停用（核心包 false，按钮灰化）</summary>
    public bool CanUninstall
    {
        get => _canUninstall;
        set { if (_canUninstall != value) { _canUninstall = value; Raise(nameof(CanUninstall)); } }
    }

    public string Description
    {
        get => _description;
        set { if (_description != value) { _description = value; Raise(nameof(Description)); } }
    }

    public string VersionName { get; set; } = string.Empty;

    private string _installTime = string.Empty;
    private string _lastUpdateTime = string.Empty;

    /// <summary>首次安装时间（dumpsys firstInstallTime，已格式化）</summary>
    public string InstallTime
    {
        get => _installTime;
        set { if (_installTime != value) { _installTime = value; Raise(nameof(InstallTime)); Raise(nameof(InstallTimeDisplay)); Raise(nameof(InstallToolTip)); } }
    }

    /// <summary>最近更新时间（dumpsys lastUpdateTime）</summary>
    public string LastUpdateTime
    {
        get => _lastUpdateTime;
        set { if (_lastUpdateTime != value) { _lastUpdateTime = value; Raise(nameof(LastUpdateTime)); Raise(nameof(InstallToolTip)); } }
    }

    /// <summary>列表显示文本：无数据时显示破折号</summary>
    public string InstallTimeDisplay => string.IsNullOrEmpty(InstallTime) ? "—" : InstallTime;

    /// <summary>悬停提示：首次安装与最近更新</summary>
    public string InstallToolTip =>
        string.IsNullOrEmpty(InstallTime) && string.IsNullOrEmpty(LastUpdateTime)
            ? "设备未提供安装时间信息（部分 ROM 不输出 firstInstallTime）"
            : string.IsNullOrEmpty(LastUpdateTime)
                ? $"首次安装：{InstallTime}"
                : $"首次安装：{InstallTime}{Environment.NewLine}最近更新：{LastUpdateTime}";

    public string SourceApkPath { get; set; } = string.Empty;

    public string Remark
    {
        get => _remark;
        set { if (_remark != value) { _remark = value; Raise(nameof(Remark)); } }
    }

    /// <summary>知识库条目名（HonorPackageDb.json 的 Name；未收录为空）</summary>
    public string KbName
    {
        get => _kbName;
        set { if (_kbName != value) { _kbName = value; Raise(nameof(KbName)); Raise(nameof(KbDisplay)); } }
    }
    private string _kbName = string.Empty;

    /// <summary>知识库条目描述（HonorPackageDb.json 的 Desc；未收录为空）</summary>
    public string KbDescription
    {
        get => _kbDescription;
        set { if (_kbDescription != value) { _kbDescription = value; Raise(nameof(KbDescription)); } }
    }
    private string _kbDescription = string.Empty;

    /// <summary>知识库列显示文本：Name + 换行 + Desc（未收录显示「未收录」）</summary>
    public string KbDisplay =>
        string.IsNullOrEmpty(KbName)
            ? "未收录"
            : (string.IsNullOrEmpty(KbDescription) ? KbName : KbName + Environment.NewLine + KbDescription);
    /// <summary>未知包 = 知识库未收录（操作时强制二次确认）</summary>
    public bool IsUnknown { get; set; }

    private bool _isMalicious;
    private string _maliciousName = string.Empty;
    private string _maliciousCategory = string.Empty;
    private string _maliciousReason = string.Empty;
    private string _maliciousSeverity = string.Empty;
    private string _maliciousSource = string.Empty;

    /// <summary>是否命中恶意应用特征库</summary>
    public bool IsMalicious
    {
        get => _isMalicious;
        set { if (_isMalicious != value) { _isMalicious = value; Raise(nameof(IsMalicious)); Raise(nameof(MaliciousDisplay)); Raise(nameof(MaliciousToolTip)); } }
    }

    /// <summary>命中的风险名称</summary>
    public string MaliciousName
    {
        get => _maliciousName;
        set { if (_maliciousName != value) { _maliciousName = value; Raise(nameof(MaliciousName)); Raise(nameof(MaliciousToolTip)); } }
    }

    /// <summary>恶意类型</summary>
    public string MaliciousCategory
    {
        get => _maliciousCategory;
        set { if (_maliciousCategory != value) { _maliciousCategory = value; Raise(nameof(MaliciousCategory)); Raise(nameof(MaliciousDisplay)); Raise(nameof(MaliciousToolTip)); } }
    }

    /// <summary>风险说明</summary>
    public string MaliciousReason
    {
        get => _maliciousReason;
        set { if (_maliciousReason != value) { _maliciousReason = value; Raise(nameof(MaliciousReason)); Raise(nameof(MaliciousToolTip)); } }
    }

    /// <summary>危险程度：高危 / 中危 / 疑似</summary>
    public string MaliciousSeverity
    {
        get => _maliciousSeverity;
        set { if (_maliciousSeverity != value) { _maliciousSeverity = value; Raise(nameof(MaliciousSeverity)); Raise(nameof(MaliciousDisplay)); Raise(nameof(MaliciousToolTip)); } }
    }

    /// <summary>情报来源说明</summary>
    public string MaliciousSource
    {
        get => _maliciousSource;
        set { if (_maliciousSource != value) { _maliciousSource = value; Raise(nameof(MaliciousSource)); Raise(nameof(MaliciousToolTip)); } }
    }

    /// <summary>列表徽章文本：危险程度 + 恶意类型</summary>
    public string MaliciousDisplay => !IsMalicious
        ? string.Empty
        : string.IsNullOrEmpty(MaliciousCategory) ? MaliciousSeverity : MaliciousSeverity + " · " + MaliciousCategory;

    /// <summary>悬停提示：完整风险说明与免责声明</summary>
    public string MaliciousToolTip => !IsMalicious
        ? string.Empty
        : string.Join(Environment.NewLine,
            MaliciousName,
            $"类型：{MaliciousCategory}",
            $"危险程度：{MaliciousSeverity}",
            $"说明：{MaliciousReason}",
            $"来源：{MaliciousSource}",
            string.Empty,
            "仅作风险提示，请结合权限与行为人工核实。");

    /// <summary>会话内操作历史（时间 + 动作 + 结果）</summary>
    public ObservableCollection<string> HistoryView { get; } = new();

    public string TypeDisplay => PackageType switch
    {
        PackageType.ThirdParty => "第三方",
        PackageType.SystemNormal => "系统",
        PackageType.SystemCritical => "核心系统",
        _ => "?",
    };

    public string RiskDisplay => UninstallRisk switch
    {
        RiskLevel.Safe => "安全",
        RiskLevel.Low => "低风险",
        RiskLevel.High => "高风险",
        RiskLevel.Forbidden => "禁止操作",
        _ => "?",
    };

    public string StatusDisplay => Status switch
    {
        PackageStatus.Enabled => "已启用",
        PackageStatus.Disabled => "已停用",
        PackageStatus.Uninstalled => "已卸载",
        _ => "?",
    };

    /// <summary>操作按钮文案：第三方=卸载，系统=停用</summary>
    public string ActionButtonText => PackageType switch
    {
        PackageType.ThirdParty => "卸载",
        PackageType.SystemNormal => "停用",
        _ => "停用",
    };

    public event PropertyChangedEventHandler? PropertyChanged;

    private void Raise(string name) =>
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));

    public void AddHistory(string action) =>
        HistoryView.Insert(0, $"[{DateTime.Now:HH:mm:ss}] {action}");
}
