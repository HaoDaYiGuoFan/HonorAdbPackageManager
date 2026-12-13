namespace HonorAdbPackageManager.Models;

/// <summary>恶意应用特征库中的单条记录（包名 / 特征 + 风险说明）</summary>
public class MaliciousEntry
{
    /// <summary>风险名称（如：伪装系统更新）</summary>
    public string Name { get; set; } = string.Empty;

    /// <summary>恶意类型（如：短信窃取 / 广告木马）</summary>
    public string Category { get; set; } = string.Empty;

    /// <summary>风险说明（为什么被收录、有哪些危害）</summary>
    public string Reason { get; set; } = string.Empty;

    /// <summary>危险程度：高危 / 中危 / 疑似</summary>
    public string Severity { get; set; } = "疑似";

    /// <summary>情报来源说明（公开资讯归纳 / 安全厂商通报等）</summary>
    public string Source { get; set; } = string.Empty;

    /// <summary>匹配方式：Exact（默认）/ Prefix / Contains</summary>
    public string MatchMode { get; set; } = "Exact";
}

/// <summary>恶意应用特征库根对象</summary>
public class MaliciousDatabase
{
    public string SchemaVersion { get; set; } = "1";
    public string UpdatedAt { get; set; } = string.Empty;

    /// <summary>免责声明：仅提示风险，不构成定性结论</summary>
    public string Disclaimer { get; set; } = string.Empty;

    /// <summary>键为包名或包名特征片段</summary>
    public Dictionary<string, MaliciousEntry> Packages { get; set; } = new();
}
