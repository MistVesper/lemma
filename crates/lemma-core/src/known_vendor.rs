use serde::{Deserialize, Serialize};

/// A model vendor whose extensions the catalogs name and whose brand clients draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum KnownVendor {
    /// OpenAI, the vendor of GPT.
    Openai,
    /// Anthropic, the vendor of Claude.
    Anthropic,
    /// Google, the vendor of Gemini.
    Gemini,
    /// `DeepSeek`.
    Deepseek,
    /// Z.ai, the vendor of GLM.
    Glm,
    /// Moonshot AI, the vendor of Kimi.
    Kimi,
    /// Alibaba Cloud, the vendor of Qwen.
    Qwen,
}
