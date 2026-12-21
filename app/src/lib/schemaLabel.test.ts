import { describe, expect, it } from "vitest";
import { en } from "./i18n/en";
import { de } from "./i18n/de";
import { schemaLabel } from "./schemaLabel";

describe("schemaLabel", () => {
  it("names the DK pain.001.001.09 subsets apart", () => {
    expect(schemaLabel("pain.001.001.09.xsd", en)).toBe("SEPA credit transfer (DK)");
    expect(schemaLabel("pain.001.001.09_AXZ_GBIC_5.xsd", en)).toBe("Foreign payment (DK AXZ)");
    expect(schemaLabel("pain.001.001.09_CCU_GBIC_5.xsd", en)).toBe("Urgent euro transfer (DK CCU)");
    expect(schemaLabel("pain.001.001.09_CCU_GBIC_5.xsd", de)).toBe("Euro-Eilüberweisung (DK CCU)");
  });

  it("returns undefined for unknown schemas", () => {
    expect(schemaLabel("made-up.xsd", en)).toBeUndefined();
    expect(schemaLabel("", en)).toBeUndefined();
    expect(schemaLabel("constructor", de)).toBeUndefined();
  });
});
