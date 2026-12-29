/** O site não fez o que a pessoa pediu. A mensagem é para ela ler. */
export class Refused extends Error {}

/** Lê a resposta do site. Sem corpo, devolve `undefined`. */
export async function readAnswer(response: Response): Promise<unknown> {
  const isData = response.headers.get("Content-Type")?.startsWith("application/json");
  const data: unknown = isData ? await response.json() : undefined;
  if (response.ok) return data;
  const { message } = (data ?? {}) as { message?: string };
  throw new Refused(message ?? "O site não aceitou esta mudança. Recarregue a página e tente de novo.");
}
