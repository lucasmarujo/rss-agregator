import { $ } from "./dom.ts";
import { setUpInstall } from "./install.ts";
import { setUpLanguage } from "./lang.ts";
import { setUpNavigation } from "./navigate.ts";
import { setUpPhotos } from "./photos.ts";
import { setUpSaved } from "./saved.ts";
import { setUpScenery } from "./scenery.ts";
import { setUpSearch, setUpSearchPage } from "./search.ts";
import { setUpSettings } from "./settings.ts";
import { setUpEditSource, setUpNewSource, setUpSourceList } from "./sources.ts";
import { setUpStories } from "./stories.ts";
import { longDate } from "./today.ts";
import { setUpEditTopic, setUpTopic, setUpTopicList } from "./topics.ts";
import { setUpTranslation, translatePage } from "./translate.ts";

const refreshScenery = setUpScenery();
const refreshSearch = setUpSearch();

/** Liga o que a página à vista usa. */
function setUpPage(): void {
  const today = $("#today");
  if (today) today.textContent = longDate(new Date());
  refreshSearch();
  setUpStories();
  if ($("#search-form")) setUpSearchPage();
  if ($("#saved-notice")) setUpSaved();
  if ($("#test-source")) setUpNewSource();
  else if ($(".source-list")) setUpSourceList();
  if ($("#edit-source")) setUpEditSource();
  if ($(".topic-list")) setUpTopicList();
  if ($("#leave-topic")) setUpTopic();
  if ($("#edit-topic")) setUpEditTopic();
  if ($("#settings")) setUpSettings();
  if ($("#install")) setUpInstall();
  void translatePage();
}

setUpPhotos();
setUpLanguage();
setUpTranslation();
setUpPage();
setUpNavigation(() => {
  setUpPage();
  refreshScenery();
});
