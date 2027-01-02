use lemma_core::KnownVendor::{self, Anthropic, Deepseek, Gemini, Glm, Kimi, Openai, Qwen};
use lemma_surface::{ResolvedVendor, resolve_model_vendor, resolve_provider_vendor};

const PROXY: &str = "https://proxy.example.com/v1";

fn detected(model_id: &str, base_url: &str) -> Option<KnownVendor> {
    match resolve_model_vendor("", model_id, base_url) {
        Some(ResolvedVendor::Known(vendor)) => Some(vendor),
        Some(ResolvedVendor::Custom(name)) => panic!("{model_id} resolved to custom {name}"),
        None => None,
    }
}

#[test]
fn a_declared_vendor_wins_over_the_host_and_the_id() {
    for (vendor, expected) in [
        ("openai", Openai),
        ("anthropic", Anthropic),
        ("gemini", Gemini),
        ("google", Gemini),
        ("deepseek", Deepseek),
        ("glm", Glm),
        ("zhipu", Glm),
        ("kimi", Kimi),
        ("moonshot", Kimi),
        (" Qwen ", Qwen),
    ] {
        assert_eq!(
            resolve_model_vendor(vendor, "mistral/claude-5", "https://api.mistral.ai"),
            Some(ResolvedVendor::Known(expected)),
            "{vendor}"
        );
    }
    assert_eq!(
        resolve_model_vendor(" acme ", "openai/gpt-5", "https://api.openai.com/v1"),
        Some(ResolvedVendor::Custom("acme".to_owned()))
    );
}

#[test]
fn an_official_host_wins_over_the_id() {
    for (base_url, expected) in [
        ("https://api.openai.com/v1", Openai),
        ("https://eu.api.openai.com/v1", Openai),
        ("https://API.Anthropic.com", Anthropic),
        ("https://generativelanguage.googleapis.com", Gemini),
        ("https://user:secret@api.deepseek.com:443/v1", Deepseek),
        ("https://open.bigmodel.cn/api/paas/v4", Glm),
        ("https://bigmodel.cn", Glm),
        ("https://api.z.ai/api/paas/v4", Glm),
        ("https://z.ai?x=1", Glm),
        ("https://api.moonshot.cn/v1", Kimi),
        ("https://api.moonshot.ai/v1", Kimi),
        ("https://dashscope.aliyuncs.com/compatible-mode/v1", Qwen),
        ("dashscope-intl.aliyuncs.com/compatible-mode/v1", Qwen),
        ("https://dashscope-us.aliyuncs.com/compatible-mode/v1", Qwen),
    ] {
        assert_eq!(
            detected("meta/claude-5", base_url),
            Some(expected),
            "{base_url}"
        );
    }
    for base_url in [
        PROXY,
        "https://notz.ai",
        "https://api.openai.com.evil.dev",
        "https://proxy.example.com/api.openai.com",
        "https://oss.aliyuncs.com",
        "",
        "x",
    ] {
        assert_eq!(detected("custom-1", base_url), None, "{base_url}");
    }
}

#[test]
fn an_organization_wins_over_the_model_family() {
    for (model_id, expected) in [
        ("openai/o9", Openai),
        ("anthropic/opus", Anthropic),
        ("Google/gemma-4", Gemini),
        ("deepseek/r2", Deepseek),
        ("deepseek-ai/Janus", Deepseek),
        ("z-ai/glm-5", Glm),
        ("zai-org/x", Glm),
        ("thudm/cogview", Glm),
        ("zhipuai/x", Glm),
        ("moonshotai/gpt-like", Kimi),
        ("qwen/claude-5-distill", Qwen),
        ("alibaba/wan", Qwen),
    ] {
        assert_eq!(detected(model_id, PROXY), Some(expected), "{model_id}");
    }
    assert_eq!(detected("openai", PROXY), None, "no organization");
}

#[test]
fn a_model_family_matches_only_at_the_start_of_the_last_segment() {
    for (model_id, expected) in [
        ("gpt-5.4", Openai),
        ("chatgpt-4o-latest", Openai),
        ("o1", Openai),
        ("relay/o3-mini", Openai),
        ("o4-mini", Openai),
        ("Claude-Sonnet-5", Anthropic),
        ("claude_5", Anthropic),
        ("gemini-2.5-flash", Gemini),
        ("deepseek.r2", Deepseek),
        ("zhipu/glm-4.6", Glm),
        ("chatglm3", Glm),
        ("kimi-k3", Kimi),
        ("moonshot-v1-8k", Kimi),
        ("accounts/fireworks/models/qwen3-235b", Qwen),
        ("qwq-32b", Qwen),
    ] {
        assert_eq!(detected(model_id, PROXY), Some(expected), "{model_id}");
    }
    for model_id in [
        "my-gpt-5",
        "gptq-7b",
        "claudette",
        "geminiflash",
        "o2-mini",
        "o3x",
        "llama-4-qwen-distill",
        "claude/llama-4",
        "",
    ] {
        assert_eq!(detected(model_id, PROXY), None, "{model_id}");
    }
}

#[test]
fn a_provider_takes_the_vendor_its_id_names_before_the_one_in_its_name() {
    for (provider_id, name, expected) in [
        ("google", "Google", Some(Gemini)),
        ("anthropic", "Work", Some(Anthropic)),
        ("openai-proxy", "Kimi", Some(Openai)),
        ("work", "Kimi mirror", Some(Kimi)),
        ("z-ai", "", Some(Glm)),
        ("work", "Z.ai", Some(Glm)),
        ("work", "Alibaba Qwen", Some(Qwen)),
        ("work", "DeepSeek", Some(Deepseek)),
        ("work", "Mirror", None),
    ] {
        assert_eq!(
            resolve_provider_vendor(provider_id, name),
            expected,
            "{provider_id} {name}"
        );
    }
}
