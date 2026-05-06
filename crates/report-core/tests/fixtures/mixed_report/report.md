# Week 12 Efficacy Snapshot

The primary endpoint was analyzed at Week 12.

```{tableout #tbl-week12}
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  population EFFFL
  title "Change from Baseline at Week 12"
  method ancova
  report estimate, ci95, p_value
end
```

Figure @fig-profile displays the endpoint trajectory.

```{figureout #fig-profile}
figure CHG by AVISIT
  pattern longitudinal_profile
  use ADEFF
  population EFFFL
  title "Mean Change Over Time"
  series TRT01A
  color TRT01A
  stat mean_ci
  layer line
  layer point
  layer ribbon ci95
end
```
