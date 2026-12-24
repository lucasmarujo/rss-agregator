import { $ } from "./dom.ts";
import { setUpNavigation } from "./navigate.ts";
import { setUpScenery } from "./scenery.ts";
import { setUpNewSource, setUpSourceList } from "./sources.ts";

const refreshScenery = setUpScenery();

/** Liga o que a página à vista usa. */
function setUpPage(): void {
  if ($(".source-list")) setUpSourceList();
  if ($("#test-source")) setUpNewSource();
}

setUpPage();
setUpNavigation(() => {
  setUpPage();
  refreshScenery();
});
