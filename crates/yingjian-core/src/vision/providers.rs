use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionProvider {
    pub id: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    #[serde(rename = "baseURL")]
    pub base_url: &'static str,
    pub console: &'static str,
    pub default_model: &'static str,
    pub models: &'static [&'static str],
    pub is_custom: bool,
}

pub const PROVIDERS: &[VisionProvider] = &[
    VisionProvider {
        id: "deepseek",
        name: "DeepSeek",
        short_name: "DeepSeek",
        base_url: "https://api.deepseek.com/v1",
        console: "platform.deepseek.com",
        default_model: "deepseek-flash",
        models: &["deepseek-flash"],
        is_custom: false,
    },
    VisionProvider {
        id: "moonshot",
        name: "Moonshot（Kimi）",
        short_name: "Kimi",
        base_url: "https://api.moonshot.cn/v1",
        console: "platform.moonshot.cn",
        default_model: "kimi-k2.5",
        models: &[
            "kimi-k2.5",
            "kimi-k3",
            "kimi-k3.1-pro",
            "kimi-k3.1-pro-highspeed",
        ],
        is_custom: false,
    },
    VisionProvider {
        id: "qwen",
        name: "通义千问（百炼）",
        short_name: "通义千问",
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        console: "bailian.console.aliyun.com",
        default_model: "qwen3.6-flash",
        models: &["qwen3.6-flash", "qwen3.6-plus", "qwen4-max", "qwen-vl-max"],
        is_custom: false,
    },
    VisionProvider {
        id: "ark",
        name: "火山方舟（豆包）",
        short_name: "豆包",
        base_url: "https://ark.cn-beijing.volces.com/api/v3",
        console: "console.volcengine.com/ark",
        default_model: "doubao-seed-1-6-vision-250815",
        models: &[
            "doubao-seed-1-6-vision-250815",
            "doubao-1-5-vision-pro-32k-250115",
        ],
        is_custom: false,
    },
    VisionProvider {
        id: "gemini",
        name: "Google Gemini",
        short_name: "Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        console: "aistudio.google.com",
        default_model: "gemini-2.5-flash",
        models: &[
            "gemini-2.5-flash",
            "gemini-2.5-flash-lite",
            "gemini-2.5-pro",
        ],
        is_custom: false,
    },
    VisionProvider {
        id: "openai",
        name: "OpenAI",
        short_name: "OpenAI",
        base_url: "https://api.openai.com/v1",
        console: "platform.openai.com",
        default_model: "gpt-4.1-mini",
        models: &["gpt-4.1-mini", "gpt-4.1", "gpt-4o-mini"],
        is_custom: false,
    },
    VisionProvider {
        id: "custom",
        name: "自定义（OpenAI 兼容）",
        short_name: "自定义 AI",
        base_url: "https://api.openai.com/v1",
        console: "任意支持 /chat/completions 的服务",
        default_model: "",
        models: &[],
        is_custom: true,
    },
];

pub fn provider(id: &str) -> &'static VisionProvider {
    PROVIDERS
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&PROVIDERS[0])
}
