$(() => {
    const $content = $('.sl_content');
    $content.find('.card_i:first-of-type').addClass('run');
    let busy = false;

    $('.sld_trigger').on('click', () => {
        if (busy) return;           // защита от двойного клика
        busy = true;
        const $cards = $content.find('.card_i');
        $cards.removeClass('run active');
        $cards.find('img').addClass('out');

        setTimeout(() => {
            $content.append($content.find('.card_i:first')); // ротация
            $cards.find('img').removeClass('out');
            $content.find('.card_i:first-of-type').addClass('active');
            busy = false;
        }, 800);
    });
});