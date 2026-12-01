use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{
        CallToolRequestParams, ClientConfig, Implementation, ServerCapabilities, ServerConfig,
    },
    service::{RoleClient, RunningService},
    tool, tool_handler, tool_router,
    transport::{
        stdio,
        streamable_http_client::{
            StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
        },
    },
    ServerHandler, ServiceExt,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::{borrow::Cow, sync::Arc};
use tokio::sync::Mutex;

#[derive(Clone)]
struct StdioMcpProxy {
    client: Arc<Mutex<RunningService<RoleClient, rmcp::model::InitializeRequestParams>>>,
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct CallToolArgs {
    service_id: String,
    tool_name: String,
    arguments: Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct TaskIdArgs {
    task_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PromptArgs {
    prompt: String,
}

impl StdioMcpProxy {
    fn new(client: RunningService<RoleClient, rmcp::model::InitializeRequestParams>) -> Self {
        Self {
            client: Arc::new(Mutex::new(client)),
            tool_router: Self::tool_router(),
        }
    }

    async fn call(
        &self,
        name: &'static str,
        arguments: Option<serde_json::Map<String, Value>>,
    ) -> String {
        let mut params = CallToolRequestParams::new(Cow::Borrowed(name));
        params.arguments = arguments;
        match self.client.lock().await.peer().call_tool(params).await {
            Ok(result) => serde_json::to_string(&result).unwrap_or_else(|_| "null".to_owned()),
            Err(error) => format!("Cupbox MCP 请求失败：{error}"),
        }
    }
}

#[tool_router(router = tool_router)]
impl StdioMcpProxy {
    /// Return the status of the connected Cupbox workstation.
    #[tool]
    async fn cupbox_status(&self) -> String {
        self.call("cupbox_status", None).await
    }

    /// List tools Cupbox has explicitly enabled for Agent access.
    #[tool]
    async fn cupbox_list_tools(&self) -> String {
        self.call("cupbox_list_tools", None).await
    }

    /// Return the active Cupbox workspace path, if one is open.
    #[tool]
    async fn cupbox_get_workspace(&self) -> String {
        self.call("cupbox_get_workspace", None).await
    }

    /// List saved Agent task summaries after Cupbox approval.
    #[tool]
    async fn cupbox_list_tasks(&self) -> String {
        self.call("cupbox_list_tasks", None).await
    }

    /// Read saved Agent task events after Cupbox approval.
    #[tool]
    async fn cupbox_task_events(&self, params: Parameters<TaskIdArgs>) -> String {
        self.call_with(
            "cupbox_task_events",
            serde_json::json!({ "taskId": params.0.task_id }),
        )
        .await
    }

    /// Read task file diffs after Cupbox approval.
    #[tool]
    async fn cupbox_task_diff(&self, params: Parameters<TaskIdArgs>) -> String {
        self.call_with(
            "cupbox_task_diff",
            serde_json::json!({ "taskId": params.0.task_id }),
        )
        .await
    }

    /// Read the active workspace Git status after Cupbox approval.
    #[tool]
    async fn cupbox_git_status(&self) -> String {
        self.call("cupbox_git_status", None).await
    }

    /// Start a local Agent coding task after Cupbox approval.
    #[tool]
    async fn cupbox_start_agent_task(&self, params: Parameters<PromptArgs>) -> String {
        self.call_with(
            "cupbox_start_agent_task",
            serde_json::json!({ "prompt": params.0.prompt }),
        )
        .await
    }

    /// Cancel an Agent task after Cupbox approval.
    #[tool]
    async fn cupbox_cancel_task(&self, params: Parameters<TaskIdArgs>) -> String {
        self.call_with(
            "cupbox_cancel_task",
            serde_json::json!({ "taskId": params.0.task_id }),
        )
        .await
    }

    /// Call a connected Cupbox MCP tool. Cupbox waits for approval in its desktop window.
    #[tool]
    async fn cupbox_call_tool(&self, params: Parameters<CallToolArgs>) -> String {
        let mut arguments = serde_json::Map::new();
        arguments.insert("serviceId".to_owned(), Value::String(params.0.service_id));
        arguments.insert("toolName".to_owned(), Value::String(params.0.tool_name));
        arguments.insert("arguments".to_owned(), params.0.arguments);
        self.call("cupbox_call_tool", Some(arguments)).await
    }

    async fn call_with(&self, name: &'static str, value: Value) -> String {
        self.call(name, value.as_object().cloned()).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for StdioMcpProxy {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("cupbox-mcp", env!("CARGO_PKG_VERSION")))
    }
}

pub async fn run_stdio_proxy() -> Result<(), String> {
    let url = std::env::var("CUPBOX_MCP_URL")
        .map_err(|_| "CUPBOX_MCP_URL is not configured".to_owned())?;
    let token = std::env::var("CUPBOX_MCP_TOKEN")
        .map_err(|_| "CUPBOX_MCP_TOKEN is not configured".to_owned())?;
    let parsed = reqwest::Url::parse(&url).map_err(|_| "CUPBOX_MCP_URL is invalid".to_owned())?;
    if parsed.scheme() != "http"
        || parsed.host_str() != Some("127.0.0.1")
        || parsed.path() != "/mcp"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || token.trim().is_empty()
    {
        return Err(
            "CUPBOX MCP proxy only accepts a loopback Cupbox URL and non-empty token".into(),
        );
    }
    let config = StreamableHttpClientTransportConfig::with_uri(url).auth_header(token);
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Unable to create HTTP client".to_owned())?;
    let transport = StreamableHttpClientTransport::with_client(http, config);
    let client = ClientConfig::default()
        .serve(transport)
        .await
        .map_err(|_| {
            "Cannot connect to Cupbox. Open Cupbox and enable External AI access.".to_owned()
        })?;
    let server = StdioMcpProxy::new(client)
        .serve(stdio())
        .await
        .map_err(|_| "Unable to start Cupbox stdio MCP bridge".to_owned())?;
    server
        .waiting()
        .await
        .map_err(|_| "Cupbox stdio MCP bridge stopped".to_owned())?;
    Ok(())
}
