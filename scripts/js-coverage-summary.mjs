// Node's documented reporter event carries unrounded coverage counts.
export default async function* coverageSummary(source) {
  for await (const event of source) {
    if (event.type === 'test:coverage') yield `${JSON.stringify(event.data.summary)}\n`;
  }
}
