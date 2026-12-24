/**
 * What somebody asked for with a control that goes away as it is shown: the control had the focus, so what takes its
 * place takes the focus too. The sidebar, which stays, does not ask.
 */
type Asked = "page" | "person" | "posts";

let asked: { what: Asked; simulationId: string } | null = null;

/** Says what is about to be shown of a simulation. */
export function askFor(what: Asked, simulationId: string): void {
  asked = { what, simulationId };
}

/** Whether this was asked for. Says so once. */
export function wasAsked(what: Asked, simulationId: string): boolean {
  if (asked?.what !== what || asked.simulationId !== simulationId) return false;
  asked = null;
  return true;
}
