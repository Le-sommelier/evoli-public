// Pont macOS. Aucun montant ne quitte le processus.
#import <AppKit/AppKit.h>
#import <LocalAuthentication/LocalAuthentication.h>
#import <UserNotifications/UserNotifications.h>
#import <CoreText/CoreText.h>
#include <stdatomic.h>

static atomic_int authState;
static atomic_int notifState;
int ev_auth(int start) {
    if (start && atomic_load(&authState)!=1) {
        LAContext *context=[LAContext new];
        atomic_store(&authState,1);
        [context evaluatePolicy:LAPolicyDeviceOwnerAuthentication
                 localizedReason:@"Accéder à votre patrimoine dans Evoli"
                 reply:^(BOOL success,NSError * __unused error) {
                    atomic_store(&authState,success ? 2 : -1);
                 }];
    }
    return atomic_load(&authState);
}
// Les mutations sont sérialisées sur le fil principal. Un ancien rappel
// d’autorisation ne doit pas annuler une désactivation plus récente.
static unsigned generation;
int ev_notif(int day,int done) {
    if (day<0) return atomic_load(&notifState);
    if (!NSBundle.mainBundle.bundleIdentifier || day>28) return -1;
    UNUserNotificationCenter *center=UNUserNotificationCenter.currentNotificationCenter;
    unsigned current=++generation;
    NSMutableArray *keys=[NSMutableArray arrayWithObject:@"evoli.releve"];
    for (int n=0;n<36;n++) [keys addObject:[NSString stringWithFormat:@"evoli.releve.%d",n]];
    [center removePendingNotificationRequestsWithIdentifiers:keys];
    [center removeDeliveredNotificationsWithIdentifiers:keys];
    if (!day) {atomic_store(&notifState,0);return 0;}
    atomic_store(&notifState,1);
    [center requestAuthorizationWithOptions:UNAuthorizationOptionAlert completionHandler:^(BOOL ok,NSError *error){
      dispatch_async(dispatch_get_main_queue(), ^{
        if(current!=generation) return;
        if(!ok || error){atomic_store(&notifState,-1);return;}
        UNMutableNotificationContent *msg=[UNMutableNotificationContent new];
        msg.title=@"Evoli";
        msg.body=@"Votre relevé mensuel est prêt à être complété.";
        NSCalendar *cal=NSCalendar.currentCalendar;
        NSDate *now=NSDate.date;
        NSDateComponents *base=[cal components:NSCalendarUnitYear|NSCalendarUnitMonth fromDate:now];
        base.day=day; base.hour=18; base.minute=0;
        NSDate *first=[cal dateFromComponents:base];
        if(!first){atomic_store(&notifState,-1);return;}
        BOOL skip=done && [first compare:now]==NSOrderedDescending;
        // Si ce mois est déjà terminé, conserver trois ans de rappels, même
        // sans nouvelle ouverture après la première échéance.
        int count=skip ? 36 : 1;
        __block int pending=count;
        __block BOOL failed=NO;
        for(int i=0;i<count;i++){
            NSDateComponents *date=[NSDateComponents new];
            if(skip){
                NSDate *next=[cal dateByAddingUnit:NSCalendarUnitMonth value:i+1 toDate:first options:0];
                date=[cal components:NSCalendarUnitYear|NSCalendarUnitMonth fromDate:next];
            }
            date.day=day; date.hour=18; date.minute=0;
            UNCalendarNotificationTrigger *trigger=[UNCalendarNotificationTrigger triggerWithDateMatchingComponents:date repeats:!skip];
            UNNotificationRequest *r=[UNNotificationRequest requestWithIdentifier:keys[i+1] content:msg trigger:trigger];
            [center addNotificationRequest:r withCompletionHandler:^(NSError *err){
                dispatch_async(dispatch_get_main_queue(), ^{
                    if(current!=generation) return;
                    if(err) failed=YES;
                    if(--pending==0) atomic_store(&notifState,failed ? -1 : 2);
                });
            }];
        }
      });
    }];
    return 1;
}

static void label(CGContextRef ctx,NSString *txt,double x,double y,double size,BOOL light){
    CTFontRef font=CTFontCreateWithName(size>16?CFSTR("AvenirNext-Bold"):CFSTR("AvenirNext-Medium"),size,NULL);
    CGColorRef col=light?CGColorCreateGenericRGB(0.95,0.99,0.96,1):CGColorCreateGenericRGB(0.06,0.23,0.20,1);
    NSDictionary *attrs=@{(__bridge NSString*)kCTFontAttributeName:(__bridge id)font,(__bridge NSString*)kCTForegroundColorAttributeName:(__bridge id)col};
    NSAttributedString *s=[[NSAttributedString alloc] initWithString:txt attributes:attrs];
    CTLineRef line=CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)s);
    double width=CTLineGetTypographicBounds(line,NULL,NULL,NULL);
    CGContextSaveGState(ctx);
    CGContextSetTextMatrix(ctx,CGAffineTransformIdentity);
    CGContextTranslateCTM(ctx,x,y);
    if(width>495)CGContextScaleCTM(ctx,495/width,1);
    CGContextSetTextPosition(ctx,0,0);
    CTLineDraw(line,ctx);
    CGContextRestoreGState(ctx);
    CFRelease(line);CGColorRelease(col);CFRelease(font);
}
void ev_pdf(int year,const char* text,void (*receive)(void*,const unsigned char*,size_t),void* handle){
    @autoreleasepool{
        NSMutableData *data=[NSMutableData data];
        CGDataConsumerRef sink=CGDataConsumerCreateWithCFData((__bridge CFMutableDataRef)data);
        CGRect box=CGRectMake(0,0,595,842);
        CGContextRef ctx=CGPDFContextCreate(sink,&box,NULL);
        CGDataConsumerRelease(sink);
        if(!ctx)return;
        NSArray *lines=[[NSString stringWithUTF8String:text] componentsSeparatedByString:@"\n"];
        NSUInteger i=0;
        while(i<lines.count){
            CGPDFContextBeginPage(ctx,NULL);
            CGContextSetRGBFillColor(ctx,0.06,0.25,0.21,1);
            CGContextFillRect(ctx,CGRectMake(0,658,595,184));
            label(ctx,[NSString stringWithFormat:@"EVOLI     /     BILAN   %d",year],43,791,13,YES);
            label(ctx,lines[1],43,737,26,YES);
            label(ctx,lines[0],43,696,13,YES);
            label(ctx,lines[2],310,696,13,YES);
            label(ctx,@"Évolution mensuelle",43,606,20,NO);
            i=MAX(i,3);
            int y=570;
            while(i<lines.count && y>65){
                label(ctx,lines[i++],43,y,12,NO);
                CGContextSetRGBFillColor(ctx,0.86,0.9,0.87,1);
                CGContextFillRect(ctx,CGRectMake(43,y-8,509,0.5));y-=30;
            }
            label(ctx,@"Document personnel     /     Evoli     ·     Données locales",43,32,10,NO);
            CGPDFContextEndPage(ctx);
        }
        CGPDFContextClose(ctx);CGContextRelease(ctx);
        receive(handle,data.bytes,data.length);
    }
}

// Le sélecteur est toujours appelé sur le fil de l’interface.
int ev_choix(int folder,char *dest,size_t cap){
    @autoreleasepool{
        NSOpenPanel *panel=NSOpenPanel.openPanel;
        panel.canChooseDirectories=folder;panel.canChooseFiles=!folder;
        panel.canCreateDirectories=folder;panel.allowsMultipleSelection=NO;
        panel.prompt=folder?@"Choisir ce dossier":@"Prévisualiser";
        if([panel runModal]!=NSModalResponseOK||!panel.URL.isFileURL)return 0;
        return [panel.URL.path getFileSystemRepresentation:dest maxLength:cap];
    }
}
