using System.Text.Json;

namespace HonorAdbPackageManager.Services;

/// <summary>
/// 恶意应用特征库：程序目录 Data\MaliciousPackageDb.json。
/// 加载策略与知识库一致（外部文件优先，失败回退内嵌资源）。
/// 仅作风险提示，命中结果需结合权限与行为人工核实。
/// </summary>
public class MaliciousPackageService
{
    private const string EmbeddedResourceName = "HonorAdbPackageManager.Data.MaliciousPackageDb.json";

    private readonly LogService _log;
    private Dictionary<string, Models.MaliciousEntry> _map =
        new(StringComparer.OrdinalIgnoreCase);
    private List<KeyValuePair<string, Models.MaliciousEntry>> _rules = new();

    /// <summary>特征条数（界面显示）</summary>
    public int Count => _map.Count;

    /// <summary>当前加载来源描述</summary>
    public string Source { get; private set; } = "内置";

    /// <summary>免责声明（供界面提示）</summary>
    public string Disclaimer { get; private set; } = string.Empty;

    public MaliciousPackageService(LogService log) => _log = log;

    /// <summary>启动加载：优先外部文件（允许用户自行维护），失败回退内嵌资源</summary>
    public void Load()
    {
        var external = Path.Combine(AppContext.BaseDirectory, "Data", "MaliciousPackageDb.json");
        if (File.Exists(external))
        {
            try
            {
                LoadFromFile(external);
                Source = $"外部({Count}条)";
                return;
            }
            catch (Exception ex)
            {
                _log.Error($"外部恶意应用库解析失败，回退内置：{ex.Message}");
            }
        }
        LoadEmbedded();
    }

    private void LoadFromFile(string path)
    {
        var json = File.ReadAllText(path);
        var db = JsonSerializer.Deserialize<Models.MaliciousDatabase>(json)
                 ?? throw new InvalidDataException("JSON 结构无效");
        Apply(db, path);
    }

    private void LoadEmbedded()
    {
        var asm = typeof(MaliciousPackageService).Assembly;
        using var stream = asm.GetManifestResourceStream(EmbeddedResourceName);
        if (stream is null)
        {
            _log.Error($"内嵌恶意应用库资源缺失：{EmbeddedResourceName}");
            _map = new(StringComparer.OrdinalIgnoreCase);
            _rules.Clear();
            Source = "内置(0条)";
            return;
        }
        var db = JsonSerializer.Deserialize<Models.MaliciousDatabase>(stream)
                 ?? new Models.MaliciousDatabase();
        Apply(db, "内嵌资源");
    }

    private void Apply(Models.MaliciousDatabase db, string origin)
    {
        _map = new Dictionary<string, Models.MaliciousEntry>(db.Packages, StringComparer.OrdinalIgnoreCase);
        // 前缀 / 包含规则按长度倒序，优先匹配更具体的特征，减少误伤
        _rules = db.Packages
            .Where(kv => !string.Equals(kv.Value.MatchMode, "Exact", StringComparison.OrdinalIgnoreCase))
            .OrderByDescending(kv => kv.Key.Length)
            .ToList();
        Disclaimer = db.Disclaimer;
        Source = $"内置({Count}条)";
        _log.Info($"恶意应用特征库已加载：{origin}（{Count} 条）");
    }

    /// <summary>匹配恶意特征；未命中返回 null。精确包名优先，其次前缀 / 包含规则。</summary>
    public Models.MaliciousEntry? Match(string packageName)
    {
        if (string.IsNullOrWhiteSpace(packageName)) return null;

        if (_map.TryGetValue(packageName, out var exact)) return exact;

        foreach (var kv in _rules)
        {
            var pattern = kv.Key;
            var hit = kv.Value.MatchMode switch
            {
                "Prefix" => packageName.StartsWith(pattern, StringComparison.OrdinalIgnoreCase),
                "Contains" => packageName.Contains(pattern, StringComparison.OrdinalIgnoreCase),
                _ => false,
            };
            if (hit) return kv.Value;
        }
        return null;
    }
}
