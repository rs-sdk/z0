interface Props {
  label: string;
  count: number;
}

export function Badge({ label, count }: Props): string {
  return <span className="badge">{label}:{count}</span>;
}

const el = <Badge label="fixtures" count={5} />;
console.log("tsx-transform: parsed");
