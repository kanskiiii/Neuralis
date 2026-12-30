/** The shortest way from one document to another over their connections, both ends included. Empty when there is none. */
export function pathBetween(edges: { a: number; b: number }[], from: number, to: number): number[] {
  const near = new Map<number, number[]>()
  for (const { a, b } of edges) for (const [x, y] of [[a, b], [b, a]]) (near.get(x) ?? near.set(x, []).get(x)!).push(y)
  const by = new Map([[from, 0]]), todo = [from]
  for (const x of todo) {
    if (x === to) break
    for (const y of near.get(x) ?? []) if (!by.has(y)) { by.set(y, x); todo.push(y) }
  }
  if (!by.has(to)) return []
  const way = [to]
  while (way[0] !== from) way.unshift(by.get(way[0])!)
  return way
}
