import { setUpArticle } from "./article.ts";
import { $ } from "./dom.ts";
import { setUpInstall } from "./install.ts";
import { setUpNavigation } from "./navigate.ts";
import { setUpPhotos } from "./photos.ts";
import { setUpSaved } from "./saved.ts";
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
  if ($("#save-story")) setUpArticle();
  if ($("#saved-notice")) setUpSaved();
  if ($("#test-source")) setUpNewSource();
  else if ($(".source-list")) setUpSourceList();
  if ($("#edit-source")) setUpEditSource();
  if ($(".topic-list")) setUpTopicList();
  if ($("#edit-topic")) setUpEditTopic();
  if ($("#settings")) setUpSettings();
  if ($("#install")) setUpInstall();
}

setUpPhotos();
setUpPage();
setUpNavigation(() => {
  setUpPage();
  refreshScenery();
});
