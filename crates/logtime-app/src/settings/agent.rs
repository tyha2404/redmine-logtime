//! "Ghi giờ & AI": the agent that reads reports, and whether this machine has it.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::*;
use logtime_core::AiAgent;
use logtime_service::ToolStatus;

use super::card;
use super::{SettingsPage, hint, said};
use crate::widgets::{Tone, field, note, section, segmented};
use crate::{model, runtime};

struct Agent {
    id: AiAgent,
    label: &'static str,
    /// The program looked for on this machine.
    program: &'static str,
    hint: &'static str,
    model: &'static str,
}

const AGENTS: [Agent; 3] = [
    Agent {
        id: AiAgent::Claude,
        label: "Claude",
        program: "claude",
        hint: "Claude Code, đăng nhập bằng tài khoản claude.ai (chạy claude rồi /login) hoặc API key.",
        model: "Model, ví dụ: sonnet, opus. Để trống: mặc định của Claude",
    },
    Agent {
        id: AiAgent::Agy,
        label: "Antigravity",
        program: "agy",
        hint: "Antigravity CLI (agy) của Google, đăng nhập bằng cách chạy agy trong Terminal. App không nạp MCP, plugin, hook và quyền tự chạy tool của bạn.",
        model: "Model, xem bằng agy models. Để trống: mặc định của Antigravity",
    },
    Agent {
        id: AiAgent::Opencode,
        label: "opencode",
        program: "opencode",
        hint: "Dùng nhà cung cấp đã đăng nhập bằng opencode auth login hoặc khai trong opencode.json (OpenAI, OpenRouter, Ollama…). App không nạp MCP, plugin của bạn.",
        model: "Model dạng nhà-cung-cấp/model, xem bằng opencode models. Để trống: mặc định của opencode",
    },
];

fn agent_of(id: AiAgent) -> (usize, &'static Agent) {
    let at = AGENTS.iter().position(|a| a.id == id).unwrap_or(0);
    (at, &AGENTS[at])
}

fn tool_line(tool: &ToolStatus, cx: &App) -> AnyElement {
    let (text, tone) = match &tool.version {
        Some(version) => (format!("{}: {version}", tool.name), Tone::Muted),
        None => {
            let (name, how) = (tool.name, tool.install_hint);
            (format!("{name}: Chưa cài. Cài bằng: {how}"), Tone::Warn)
        }
    };
    let id = SharedString::from(format!("settings-tool-{}", tool.name));
    note(id, text, tone, cx)
}

impl SettingsPage {
    pub(super) fn ai(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            self.defaults(cx),
            self.recurring_card(cx),
            self.agent_card(cx),
            self.profile.clone().into_any_element(),
        ]
    }

    pub(super) fn look_for_tools(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        cx.spawn(async move |page, cx| {
            let answer = runtime::run(async move { Ok(service.tools().await) }).await;
            let _ = page.update(cx, |page, cx| {
                page.tools = Some(answer.unwrap_or_default());
                cx.notify();
            });
        })
        .detach();
    }

    fn choose_agent(&mut self, id: AiAgent, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft.ai_agent == id {
            return;
        }
        self.draft.ai_agent = id;
        self.ai_said = None;
        // A model name only means something to its own agent; going back finds the saved one.
        let same = self.saved.ai_agent == id;
        let model = same.then(|| self.saved.ai_model.clone());
        let input = &self.boxes.model;
        input.update(cx, |input, cx| {
            input.set_value(model.unwrap_or_default(), window, cx)
        });
        self.changed(cx);
    }

    fn test_ai(&mut self, cx: &mut Context<Self>) {
        self.testing_ai = true;
        self.ai_said = None;
        cx.notify();
        let label = agent_of(self.saved.ai_agent).1.label;
        let service = model::service(cx);
        cx.spawn(async move |page, cx| {
            let answer = runtime::run(async move { service.ai_test().await }).await;
            let _ = page.update(cx, |page, cx| {
                page.testing_ai = false;
                page.follow_login_choice(cx);
                page.ai_said = Some(match answer {
                    Ok(reply) => (format!("{label} trả lời: “{reply}”").into(), Tone::Good),
                    Err(failure) => (failure.message.into(), Tone::Bad),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn agent_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let (at, agent) = agent_of(self.draft.ai_agent);
        let page = cx.entity();
        let labels = AGENTS.iter().map(|a| a.label);
        let agents = segmented(
            "settings-agent",
            labels,
            at,
            move |n, window, cx| {
                page.update(cx, |page, cx| page.choose_agent(AGENTS[n].id, window, cx));
            },
            cx,
        );
        let tools: Vec<_> = match &self.tools {
            None => vec![note(
                "settings-tools-loading",
                "Đang kiểm tra…",
                Tone::Muted,
                cx,
            )],
            Some(tools) => {
                let needed = |t: &&ToolStatus| t.name == agent.program || t.name == "uvx";
                tools
                    .iter()
                    .filter(needed)
                    .map(|t| tool_line(t, cx))
                    .collect()
            }
        };
        let model = Self::text_box("settings-model", &self.boxes.model, cx);
        let login = (agent.id == AiAgent::Claude).then(|| {
            Checkbox::new("settings-claude-login")
                .label("Không dùng ~/.claude/settings.json khi gọi Claude (dùng tài khoản claude.ai đã đăng nhập). App tự bật khi cấu hình Claude của bạn bị từ chối API key.")
                .checked(self.draft.claude_ignore_user_settings)
                .on_click(cx.listener(|this, checked, _, cx| {
                    this.draft.claude_ignore_user_settings = *checked;
                    this.changed(cx);
                }))
        });
        // The test runs what is saved: another agent on screen would mislead.
        let typed = Self::typed(&self.boxes.model, cx);
        let unsaved = self.draft.ai_agent != self.saved.ai_agent
            || typed.trim() != self.saved.ai_model.trim();
        let label = match self.testing_ai {
            true => format!("Đang gọi {}…", agent.label),
            false => format!("Chạy thử {}", agent.label),
        };
        let test = Button::new("settings-ai-test")
            .small()
            .label(label)
            .disabled(self.testing_ai || unsaved)
            .on_click(cx.listener(|this, _, _, cx| this.test_ai(cx)));
        let why = unsaved.then(|| hint("Lưu cài đặt trước khi chạy thử.", cx));
        let intro = "Agent chạy trên máy bạn và chỉ đọc Redmine qua MCP (cần uv); app tắt các công cụ chạy lệnh, sửa file của agent.";
        card(cx)
            .child(section("AI phân tích báo cáo"))
            .child(hint(intro, cx))
            .child(agents)
            .child(hint(agent.hint, cx))
            .children(tools)
            .child(field(agent.model, model, cx))
            .children(login)
            .children(said("settings-ai-result", &self.ai_said, cx))
            .child(h_flex().flex_wrap().gap_2().child(test).children(why))
            .into_any_element()
    }
}
