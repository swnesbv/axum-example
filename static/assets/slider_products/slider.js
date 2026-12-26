$(() => {
    const $item = $('.item'), $name = $('.item_name'), $text = $('.item_text');
    $item.addClass('run'); $name.addClass('run'); $text.addClass('run');
    let busy = false;

    $('.sl_trigger').on('click', () => {
        if (busy) return;
        busy = true;
        $item.removeClass('run active');
        $name.removeClass('run active');
        $text.removeClass('run active');
        $item.find('.img:first-of-type').addClass('out');

        setTimeout(() => {
            $item.append($item.find('.img:first'));
            $name.append($name.find('.title:first'));
            $text.append($text.find('.description:first'));
            $item.find('.img').removeClass('out');
            $item.addClass('active'); $name.addClass('active'); $text.addClass('active');
            $item.find('.img:first-of-type').addClass('active');
            busy = false;
        }, 800);
    });
});