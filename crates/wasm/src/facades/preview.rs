use tableout_core::{render_html, RenderHtmlRequest, RenderHtmlResponse};

// preview facade 继续保留统一入口，但真正的主线已经拆成：
// compile_shell -> render_shell_html -> execute_and_bind -> render_bound_table_html。
// web 当前仍通过一个 facade 取结果，避免把流水线细节泄漏到组件层。
pub fn render_preview(request: &RenderHtmlRequest) -> RenderHtmlResponse {
    render_html(request)
}
