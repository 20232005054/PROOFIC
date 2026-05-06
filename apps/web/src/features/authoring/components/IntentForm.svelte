<script lang="ts">
  // 当前 authoring 区域的职责已经收敛为 DSL 编辑入口。
  // 这里后续应承载 DSL 文本编辑、语法提示和错误定位，而不是前端统计表单逻辑。
  export let title = "";
</script>

<div>{title}</div>
