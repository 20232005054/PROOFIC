export function extractSampleRows(csvText: string, limit: number) {
  const [headerLine, ...lines] = csvText.trim().split("\n");
  const headers = headerLine.split(",");

  return lines.slice(0, limit).map((line, index) => {
    const values = line.split(",");
    return {
      row_index: index + 1,
      note: index === 0 ? "首行样本" : null,
      values: headers.reduce<Record<string, string>>((accumulator, header, headerIndex) => {
        accumulator[header] = values[headerIndex] ?? "";
        return accumulator;
      }, {}),
    };
  });
}
