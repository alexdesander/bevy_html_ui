// The page of a screenshot is this script. Before this code, the recorder
// defines `IMAGES = [file names], SOURCE = "the case"`. The page loads the images
// and then replaces itself by the case.
//
// By then all images are in memory, so Chromium paints the case once. If it
// paints a box before its image has loaded, it paints the box again. If it has
// decoded the image in the meantime and found it opaque, it leaves out the color
// below the image, which shows at round corners.
//
// The images are loaded and not decoded. Decoding would let Chromium leave out
// the color below an opaque image also where the image has no size.
(() => {
  let left = IMAGES.length;
  const kept = IMAGES.map((url) => {
    const image = new Image();
    // These events come before the window's load event, after which the
    // screenshot is taken.
    image.onload = image.onerror = () => {
      left -= 1;
      if (left === 0) {
        document.open();
        document.write(SOURCE);
        document.close();
      }
    };
    image.src = url;
    return image;
  });
})();
