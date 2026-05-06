# Block Index Cases

普通 Markdown 文本应该保留在 report source 中，但不会成为 executable block。

```python
print("ignored")
```

  ```{tableout #tbl-index}
summary AVAL
  pattern baseline_summary
  use ADSL
end
```

```{figureout}
figure AVAL by ADY
  pattern scatter
  use ADLB
  layer point
end
```

```{tableout #dup-index}
listing USUBJID
  use ADSL
end
```

```{figureout #dup-index}
figure CHG by AVISIT
  use ADEFF
  layer line
end
```

```{tableout #tbl-unclosed-before-figure}
contrast CHG by TRT01A
  use ADEFF
end

```{figureout #fig-after-unclosed}
figure CHG by AVISIT
  use ADEFF
  layer line
end
```
