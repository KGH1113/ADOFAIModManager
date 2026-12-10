import { describe, expect, it } from "vitest";
import { keepsOwnOptions } from "./launch-option";

describe("keepsOwnOptions", () => {
  it("finds nothing of the person's own in AMM's values alone", () => {
    expect(keepsOwnOptions('WINEDLLOVERRIDES="winhttp=n,b" %command%')).toBe(false);
    expect(
      keepsOwnOptions(
        '"/home/p/.steam/steam/steamapps/common/A Dance of Fire and Ice/run.sh" %command%',
      ),
    ).toBe(false);
    expect(keepsOwnOptions(null)).toBe(false);
  });
  it("finds options the person added around AMM's value", () => {
    expect(keepsOwnOptions('WINEDLLOVERRIDES="winhttp=n,b" gamemoderun %command%')).toBe(true);
    expect(keepsOwnOptions('"/games/ADOFAI/run.sh" %command% -force-glcore')).toBe(true);
  });
});
