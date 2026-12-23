/** The app of `FakeResultsApp.tsx`, in which something asks to compare a simulation, as a menu does. */
import { Storage } from "nsh";
import { canCompare, openComparison } from "../../src/pages/space/comparing";
import { simulations } from "../../src/state/library";
import "./FakeResultsApp";

const id = await Storage.getItem("test.compare");
/** Asks once the lists are there. */
const ask = (): void => {
  const simulation = simulations().find((one) => one.id === id);
  if (simulation && canCompare(simulation)) openComparison(simulation.id);
  else setTimeout(ask, 50);
};
ask();
