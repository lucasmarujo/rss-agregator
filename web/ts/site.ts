import { $ } from "./dom.ts";
import { setUpNavigation } from "./navigate.ts";
import { setUpScenery } from "./scenery.ts";
import { setUpEditSource, setUpNewSource, setUpSourceList } from "./sources.ts";

const refreshScenery = setUpScenery();

/** Liga o que a página à vista usa. */
function setUpPage(): void {
  if ($(".source-list")) setUpSourceList();
  if ($("#test-source")) setUpNewSource();
  if ($("#edit-source")) setUpEditSource();
}

setUpPage();
setUpNavigation(() => {
  setUpPage();
  refreshScenery();
});
