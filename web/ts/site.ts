import { $ } from "./dom.ts";
import { setUpInstall } from "./install.ts";
import { setUpNavigation } from "./navigate.ts";
import { setUpScenery } from "./scenery.ts";
import { setUpSearch } from "./search.ts";
import { setUpSettings } from "./settings.ts";
import { setUpEditSource, setUpNewSource, setUpSourceList } from "./sources.ts";
import { longDate } from "./today.ts";
import { setUpEditTopic, setUpTopicList } from "./topics.ts";

const refreshScenery = setUpScenery();
const refreshSearch = setUpSearch();

/** Liga o que a página à vista usa. */
function setUpPage(): void {
  const today = $("#today");
  if (today) today.textContent = longDate(new Date());
  refreshSearch();
  if ($(".source-list")) setUpSourceList();
  if ($("#test-source")) setUpNewSource();
  if ($("#edit-source")) setUpEditSource();
  if ($(".topic-list")) setUpTopicList();
  if ($("#edit-topic")) setUpEditTopic();
  if ($("#settings")) setUpSettings();
  if ($("#install")) setUpInstall();
}

setUpPage();
setUpNavigation(() => {
  setUpPage();
  refreshScenery();
});
