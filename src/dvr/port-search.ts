const ARABIC_NAMES: [RegExp, string][] = [
  [/و[ي]?سكي/g, "whiskey"],
  [/فودكا/g, "vodka"],
  [/تا?كيلا/g, "tequila"],
  [/لارب ?سيتي/g, "larpcity"],
  [/لارب/g, "larp"],
  [/في?كتوري/g, "victory"],
  [/دارنر/g, "darner"],
  [/فوكس ?ها?وند/g, "foxhound"],
  [/ماندي/g, "mandy"],
  [/ميني ?اكس ?اس/g, "minixs"],
]

export function portQuery(query: string): string {
  let q = query.trim().toLowerCase()
  for (const [pattern, name] of ARABIC_NAMES) q = q.replace(pattern, name)
  return q
}

export function matchesPort(p: { name: string; repo: string }, query: string): boolean {
  const q = portQuery(query)
  return !q || p.name.toLowerCase().includes(q) || p.repo.toLowerCase().includes(q)
}
