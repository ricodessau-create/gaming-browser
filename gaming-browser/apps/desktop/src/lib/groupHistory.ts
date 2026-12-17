export interface Timed {
  visitedAt: number; // Unix-Sekunden
}

export interface Group<T> {
  label: string;
  items: T[];
}

const LABELS = ["Heute", "Gestern", "Letzte 7 Tage", "Älter"] as const;

/** Tag-Nummer in lokaler Zeit (Mitternachtsgrenze des Nutzers, nicht UTC). */
function localDay(seconds: number): number {
  const date = new Date(seconds * 1000);
  return Math.floor(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000);
}

/** Sortiert nach Besuchszeit (neueste zuerst) und gruppiert nach Heute / Gestern / 7 Tage / Älter. */
export function groupByDay<T extends Timed>(items: T[], nowSeconds: number): Group<T>[] {
  const today = localDay(nowSeconds);
  const buckets: T[][] = [[], [], [], []];
  for (const item of [...items].sort((a, b) => b.visitedAt - a.visitedAt)) {
    const age = today - localDay(item.visitedAt);
    buckets[age <= 0 ? 0 : age === 1 ? 1 : age <= 7 ? 2 : 3].push(item);
  }
  return LABELS.map((label, index) => ({ label, items: buckets[index] })).filter(
    (group) => group.items.length > 0
  );
}

/** Groß-/Kleinschreibung egal; alle Suchwörter müssen in Titel oder Adresse vorkommen. */
export function matchesQuery(item: { title: string; url: string }, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const haystack = `${item.title} ${item.url}`.toLowerCase();
  return words.every((word) => haystack.includes(word));
}
