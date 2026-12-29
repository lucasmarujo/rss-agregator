/** A foto mora no site da fonte e pode ter saído do ar. Sem ela, o texto ocupa o lugar. */
export function setUpPhotos(): void {
  const drop = (image: HTMLImageElement) => {
    const photo = image.closest(".photo");
    // O quadro do vídeo fica, porque nele está o botão de assistir.
    if (photo && !photo.querySelector(".play")) photo.remove();
    else image.remove();
  };
  // O erro de uma imagem não sobe pela página, então é preciso ouvir na descida.
  document.addEventListener("error", (event) => {
    if (event.target instanceof HTMLImageElement) drop(event.target);
  }, true);
  // Estas falharam antes de o script começar.
  for (const image of document.querySelectorAll<HTMLImageElement>(".photo img")) {
    if (image.complete && image.src && !image.naturalWidth) drop(image);
  }
}
